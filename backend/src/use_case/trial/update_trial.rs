use crate::domain::errors::accessor_error;
use crate::domain::validators::accessor::accessor_validator;
use uuid::Uuid;

use crate::domain::actions::trial::update_trial;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{read_scope_for_write, save_trial};

/// name/memo は `None`: 変更なし / `Some(None)`: クリア / `Some(Some(v))`: 設定。
pub struct Input {
    pub accessor: Accessor,
    pub trial_id: Uuid,
    pub name: Option<Option<String>>,
    pub memo: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    NotFound,
    Domain(update_trial::Error),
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
    let user = accessor_validator::require_login(&input.accessor).map_err(Error::Accessor)?;
    let trial_id = TrialId(input.trial_id);
    let trial = match uow
        .trial_repository()
        .find_by_id(
            &trial_id,
            user.id(),
            read_scope_for_write(TrialScope::Trial, return_scope),
        )
        .await
    {
        Ok(Some(trial)) => trial,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Infrastructure(format!("{:?}", e))),
    };

    let command = update_trial::Command {
        name: input.name,
        memo: input.memo,
    };
    let updated = update_trial::run(trial, command).map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_trial(uow, &updated).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};

    async fn in_progress_trial(uow: &mut MockUnitOfWork) -> Trial {
        Trial::new(
            uow.seed_project(&test_owner()).await,
            Some("元の名前".to_string()),
            Some("元のメモ".to_string()),
        )
    }

    #[tokio::test]
    async fn test_execute_updates_name_and_memo_successfully() {
        let mut uow = MockUnitOfWork::default();
        let trial = in_progress_trial(&mut uow).await;
        let trial_id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial_id.0,
            name: Some(Some("新しい名前".to_string())),
            memo: Some(Some("新しいメモ".to_string())),
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert!(result.is_ok());
        let updated = result.unwrap();
        assert_eq!(updated.name(), Some("新しい名前"));
        assert_eq!(updated.memo(), Some("新しいメモ"));

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.name(), Some("新しい名前"));
        assert_eq!(saved.memo(), Some("新しいメモ"));
    }

    /// Trial で find/save しても既存の Step/Parameter が消えない回帰テスト
    #[tokio::test]
    async fn test_execute_with_trial_only_scope_does_not_lose_existing_steps_and_parameters() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};
        use crate::domain::models::step::Step;

        let mut uow = MockUnitOfWork::default();
        let mut trial = in_progress_trial(&mut uow).await;
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        let step_id = step.id().clone();
        trial.add_step(step);
        let trial_id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial_id.0,
            name: Some(Some("新しい名前".to_string())),
            memo: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;
        assert!(result.is_ok());

        let saved = uow
            .trial_repository()
            .find_by_id(&trial_id, &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.name(), Some("新しい名前"));
        assert_eq!(saved.steps().len(), 1);
        assert_eq!(saved.steps()[0].id(), &step_id);
        assert_eq!(saved.steps()[0].parameters().len(), 1);
    }

    /// 戻り値用に Step/Parameter を要求しても書き込みは Trial のままで、結果には下位レイヤーが含まれる
    #[tokio::test]
    async fn test_execute_returns_requested_layers_when_return_scope_is_full() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};
        use crate::domain::models::step::Step;

        let mut uow = MockUnitOfWork::default();
        let mut trial = in_progress_trial(&mut uow).await;
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        step = step.with_parameter(Parameter::new(
            step_id,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        ));
        trial.add_step(step);
        let trial_id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial_id.0,
            name: Some(Some("新しい名前".to_string())),
            memo: None,
        };

        let updated = execute(&mut uow, input, TrialScope::Parameter)
            .await
            .unwrap();

        assert_eq!(updated.name(), Some("新しい名前"));
        assert_eq!(updated.steps().len(), 1);
        assert_eq!(updated.steps()[0].parameters().len(), 1);
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_when_trial_does_not_exist() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            accessor: test_accessor(),
            trial_id: Uuid::new_v4(),
            name: Some(Some("新しい名前".to_string())),
            memo: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert_eq!(result.unwrap_err(), Error::NotFound);
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_trial_completed() {
        let mut uow = MockUnitOfWork::default();
        let mut trial = in_progress_trial(&mut uow).await;
        trial.complete(None);
        let trial_id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial_id.0,
            name: Some(Some("新しい名前".to_string())),
            memo: None,
        };

        let result = execute(&mut uow, input, TrialScope::Trial).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(update_trial::Error::TrialAlreadyCompleted)
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let trial = in_progress_trial(&mut uow).await;
        let trial_id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial_id.0,
            name: Some(Some("新しい名前".to_string())),
            memo: None,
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
