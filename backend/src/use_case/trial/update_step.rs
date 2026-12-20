use chrono::{DateTime, FixedOffset};
use uuid::Uuid;

use crate::domain::actions::trial::update_step;
use crate::domain::models::step::StepId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::domain::timezone::JstDateTime;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{read_scope_for_write, save_trial};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Domain(update_step::Error),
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

pub struct Input {
    pub owner_id: UserId,
    pub trial_id: Uuid,
    pub step_id: Uuid,
    pub name: Option<String>,
    /// None: 変更なし / Some(None): クリア / Some(Some(t)): t に設定
    pub started_at: Option<Option<DateTime<FixedOffset>>>,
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
            read_scope_for_write(TrialScope::Step, return_scope),
        )
        .await
    {
        Ok(Some(trial)) => trial,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Infrastructure(format!("{:?}", e))),
    };

    let trial = update_step::run(
        trial,
        update_step::Command {
            step_id: StepId(input.step_id),
            name: input.name,
            started_at: input
                .started_at
                .map(|opt| opt.map(JstDateTime::from_fixed_offset)),
        },
    )
    .map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_trial(uow, &trial, TrialScope::Step).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(trial)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::step::Step;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    async fn trial_with_step(uow: &mut MockUnitOfWork) -> (Trial, StepId) {
        let mut trial = Trial::new(uow.seed_project(&test_owner()).await, None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);
        (trial, step_id)
    }

    fn base_input(trial_id: Uuid, step_id: Uuid) -> Input {
        Input {
            owner_id: test_owner(),
            trial_id,
            step_id,
            name: None,
            started_at: None,
        }
    }

    #[tokio::test]
    async fn test_update_step_name_success() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = trial_with_step(&mut uow).await;
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, step_id.0)
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert!(result.is_ok());
        let updated = result.unwrap();
        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(step.name(), "新名称");

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        let saved_step = saved.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(saved_step.name(), "新名称");
    }

    #[tokio::test]
    async fn test_update_step_sets_and_clears_started_at() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = trial_with_step(&mut uow).await;
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let started_at = DateTime::parse_from_rfc3339("2026-01-01T09:00:00+09:00").unwrap();
        let input = Input {
            owner_id: test_owner(),
            started_at: Some(Some(started_at)),
            ..base_input(trial_id.0, step_id.0)
        };
        let result = execute(&mut uow, input, TrialScope::Step).await;
        assert!(result.is_ok());
        let updated = result.unwrap();
        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert!(step.started_at().is_some());

        let input = Input {
            owner_id: test_owner(),
            started_at: Some(None),
            ..base_input(updated.id().0, step_id.0)
        };
        let result = execute(&mut uow, input, TrialScope::Step).await;
        assert!(result.is_ok());
        let updated = result.unwrap();
        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert!(step.started_at().is_none());
    }

    /// Step で find/save しても既存の Parameter が消えない回帰テスト
    #[tokio::test]
    async fn test_execute_with_with_steps_scope_does_not_lose_existing_parameters() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};

        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = trial_with_step(&mut uow).await;
        trial
            .steps_mut()
            .iter_mut()
            .find(|s| s.id() == &step_id)
            .unwrap()
            .add_parameter(Parameter::new(
                step_id.clone(),
                ParameterContent::Text {
                    value: "打ち粉を追加".to_string(),
                },
            ));
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, step_id.0)
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;
        assert!(result.is_ok());

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        let saved_step = saved.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(saved_step.name(), "新名称");
        assert_eq!(saved_step.parameters().len(), 1);
    }

    /// 戻り値用に Parameter を要求しても書き込みは Step のままで、結果には Parameter が含まれる
    #[tokio::test]
    async fn test_execute_returns_requested_layers_when_return_scope_is_full() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};

        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = trial_with_step(&mut uow).await;
        trial
            .steps_mut()
            .iter_mut()
            .find(|s| s.id() == &step_id)
            .unwrap()
            .add_parameter(Parameter::new(
                step_id.clone(),
                ParameterContent::Text {
                    value: "打ち粉を追加".to_string(),
                },
            ));
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, step_id.0)
        };

        let updated = execute(&mut uow, input, TrialScope::Parameter)
            .await
            .unwrap();

        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(step.name(), "新名称");
        assert_eq!(step.parameters().len(), 1);
    }

    #[tokio::test]
    async fn test_returns_not_found_when_trial_does_not_exist() {
        let mut uow = MockUnitOfWork::default();

        let input = base_input(Uuid::new_v4(), Uuid::new_v4());

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(result, Err(Error::NotFound));
    }

    #[tokio::test]
    async fn test_propagates_domain_error_when_step_not_found() {
        let mut uow = MockUnitOfWork::default();
        let (trial, _step_id) = trial_with_step(&mut uow).await;
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, Uuid::new_v4())
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(result, Err(Error::Domain(update_step::Error::StepNotFound)));

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved, trial);
    }

    #[tokio::test]
    async fn test_propagates_domain_error_when_trial_completed() {
        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = trial_with_step(&mut uow).await;
        trial.complete(None);
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, step_id.0)
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(
            result,
            Err(Error::Domain(update_step::Error::TrialAlreadyCompleted))
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = trial_with_step(&mut uow).await;
        let trial_id = trial.id().clone();

        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            owner_id: test_owner(),
            name: Some("新名称".to_string()),
            ..base_input(trial_id.0, step_id.0)
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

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
