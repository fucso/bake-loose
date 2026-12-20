use chrono::{DateTime, FixedOffset};
use uuid::Uuid;

use crate::domain::actions::trial::complete_trial;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::domain::timezone::JstDateTime;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{read_scope_for_write, save_trial};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub owner_id: UserId,
    pub trial_id: Uuid,
    pub completed_at: Option<DateTime<FixedOffset>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Domain(complete_trial::Error),
    ReferenceNotFound { entity: String },
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            // 参照先は Trial とは限らない（例: parameters_step_id_fkey なら Step）ため entity を保持する
            RepositoryError::NotFound { entity, .. } => Error::ReferenceNotFound { entity },
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    input: Input,
    return_scope: TrialScope,
) -> Result<Trial, Error> {
    let trial_id = TrialId(input.trial_id);
    let trial = match uow
        .trial_repository()
        .find_by_id(
            &trial_id,
            &input.owner_id,
            read_scope_for_write(TrialScope::Trial, return_scope),
        )
        .await
    {
        Ok(Some(trial)) => trial,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Infrastructure(format!("{:?}", e))),
    };

    let command = complete_trial::Command {
        completed_at: input.completed_at.map(JstDateTime::from_fixed_offset),
    };
    let completed = complete_trial::run(trial, command).map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_trial(uow, &completed, TrialScope::Trial).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(completed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::TrialStatus;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    async fn in_progress_trial(uow: &mut MockUnitOfWork) -> Trial {
        Trial::new(uow.seed_project(&test_owner()).await, None, None)
    }

    #[tokio::test]
    async fn test_execute_completes_trial_successfully() {
        let mut uow = MockUnitOfWork::default();
        let trial = in_progress_trial(&mut uow).await;
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert!(result.is_ok());
        let completed = result.unwrap();
        assert_eq!(completed.status(), &TrialStatus::Completed);
        assert!(completed.completed_at().is_some());

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.status(), &TrialStatus::Completed);
    }

    /// 戻り値用に Step/Parameter を要求しても書き込みは Trial のままで、結果には下位レイヤーが含まれる
    #[tokio::test]
    async fn test_execute_returns_requested_layers_when_return_scope_is_full() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};
        use crate::domain::models::step::Step;

        let mut uow = MockUnitOfWork::default();
        let mut trial = in_progress_trial(&mut uow).await;
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        step.add_parameter(Parameter::new(
            step.id().clone(),
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial_id.0,
            completed_at: None,
        };

        let completed = execute(&mut uow, input, TrialScope::Parameter)
            .await
            .unwrap();

        assert_eq!(completed.status(), &TrialStatus::Completed);
        assert_eq!(completed.steps().len(), 1);
        assert_eq!(completed.steps()[0].parameters().len(), 1);
    }

    #[tokio::test]
    async fn test_execute_uses_specified_completed_at() {
        let mut uow = MockUnitOfWork::default();
        let trial = in_progress_trial(&mut uow).await;
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let completed_at = JstDateTime::now().into_fixed_offset();
        let input = Input {
            owner_id: test_owner(),
            trial_id: trial_id.0,
            completed_at: Some(completed_at),
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert!(result.is_ok());
        let completed = result.unwrap();
        assert_eq!(
            completed.completed_at(),
            Some(&JstDateTime::from_fixed_offset(completed_at))
        );
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_when_trial_does_not_exist() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            owner_id: test_owner(),
            trial_id: Uuid::new_v4(),
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert_eq!(result.unwrap_err(), Error::NotFound);
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_trial_already_completed() {
        let mut uow = MockUnitOfWork::default();
        let mut trial = in_progress_trial(&mut uow).await;
        trial.complete(None);
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(complete_trial::Error::TrialAlreadyCompleted)
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let trial = in_progress_trial(&mut uow).await;
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }
}
