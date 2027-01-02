use crate::domain::errors::accessor_error;
use crate::domain::validators::accessor::accessor_validator;
use uuid::Uuid;

use crate::domain::actions::trial::update_parameter;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::parameter::{ParameterContent, ParameterId};
use crate::domain::models::step::StepId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::save_trial;

pub struct Input {
    pub accessor: Accessor,
    pub trial_id: Uuid,
    pub step_id: Uuid,
    pub parameter_id: Uuid,
    pub content: ParameterContent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    NotFound,
    Domain(update_parameter::Error),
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

pub async fn execute<U: UnitOfWork>(uow: &mut U, input: Input) -> Result<Trial, Error> {
    let user = accessor_validator::require_login(&input.accessor).map_err(Error::Accessor)?;
    // 他 Step の Parameter が未取得だと save の差分削除で消えるため Parameter まで取得する
    let trial_id = TrialId(input.trial_id);
    let trial = match uow
        .trial_repository()
        .find_by_id(&trial_id, user.id(), TrialScope::Parameter)
        .await
    {
        Ok(Some(trial)) => trial,
        Ok(None) => return Err(Error::NotFound),
        Err(e) => return Err(Error::Infrastructure(format!("{:?}", e))),
    };

    let command = update_parameter::Command {
        step_id: StepId(input.step_id),
        parameter_id: ParameterId(input.parameter_id),
        content: input.content,
    };
    let updated = update_parameter::run(trial, command).map_err(Error::Domain)?;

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
    use crate::domain::models::parameter::{Parameter, ParameterContent, ParameterId};
    use crate::domain::models::step::{Step, StepId};
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};

    async fn seed_trial_with_parameter(
        uow: &mut MockUnitOfWork,
        content: ParameterContent,
    ) -> (Trial, StepId, ParameterId) {
        let mut trial = Trial::new(uow.seed_project(&test_owner()).await, None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        let parameter = Parameter::new(step_id.clone(), content);
        let parameter_id = parameter.id().clone();
        step = step.with_parameter(parameter);
        trial.add_step(step);
        uow.trial_repository().save(&trial).await.unwrap();
        (trial, step_id, parameter_id)
    }

    #[tokio::test]
    async fn test_execute_updates_parameter_content_successfully() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id, parameter_id) = seed_trial_with_parameter(
            &mut uow,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        )
        .await;

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            parameter_id: parameter_id.0,
            content: ParameterContent::Text {
                value: "打ち粉を多めに".to_string(),
            },
        };

        let result = execute(&mut uow, input).await;

        assert!(result.is_ok());
        let updated = result.unwrap();
        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(
            step.parameters()[0].content(),
            &ParameterContent::Text {
                value: "打ち粉を多めに".to_string(),
            }
        );

        let saved = uow
            .trial_repository()
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        let saved_step = saved.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert_eq!(
            saved_step.parameters()[0].content(),
            &ParameterContent::Text {
                value: "打ち粉を多めに".to_string(),
            }
        );
        assert_eq!(saved_step.parameters()[0].id(), &parameter_id);
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_when_trial_does_not_exist() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            accessor: test_accessor(),
            trial_id: Uuid::new_v4(),
            step_id: Uuid::new_v4(),
            parameter_id: Uuid::new_v4(),
            content: ParameterContent::Text {
                value: "更新".to_string(),
            },
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(result.unwrap_err(), Error::NotFound);
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_parameter_not_found() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id, _) = seed_trial_with_parameter(
            &mut uow,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        )
        .await;

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            parameter_id: Uuid::new_v4(),
            content: ParameterContent::Text {
                value: "更新".to_string(),
            },
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(update_parameter::Error::ParameterNotFound)
        );
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_trial_already_completed() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id, parameter_id) = seed_trial_with_parameter(
            &mut uow,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        )
        .await;
        let mut trial = uow
            .trial_repository()
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        trial.complete(None);
        uow.trial_repository().save(&trial).await.unwrap();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            parameter_id: parameter_id.0,
            content: ParameterContent::Text {
                value: "更新".to_string(),
            },
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(update_parameter::Error::TrialAlreadyCompleted)
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id, parameter_id) = seed_trial_with_parameter(
            &mut uow,
            ParameterContent::Text {
                value: "打ち粉を追加".to_string(),
            },
        )
        .await;
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            accessor: test_accessor(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            parameter_id: parameter_id.0,
            content: ParameterContent::Text {
                value: "打ち粉を多めに".to_string(),
            },
        };

        let result = execute(&mut uow, input).await;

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
