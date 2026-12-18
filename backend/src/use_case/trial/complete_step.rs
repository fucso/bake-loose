//! complete_step ユースケース

use chrono::{DateTime, FixedOffset};
use uuid::Uuid;

use crate::domain::actions::trial::complete_step;
use crate::domain::models::step::StepId;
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
    pub step_id: Uuid,
    pub completed_at: Option<DateTime<FixedOffset>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Domain(complete_step::Error),
    ReferenceNotFound { entity: String },
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            // 参照先が Trial とは限らない（例: parameters_step_id_fkey なら Step）ため、
            // エンティティ名を捨てずに presentation 層へ引き渡す
            RepositoryError::NotFound { entity, .. } => Error::ReferenceNotFound { entity },
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

/// `return_scope` には呼び出し元が戻り値として必要とする Trial のレイヤーを指定する。
pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    input: Input,
    return_scope: TrialScope,
) -> Result<Trial, Error> {
    // 1. Trial取得
    // 書き込むのは Step の completed_at のみ（Step）だが、戻り値として
    // 要求されたレイヤーは併せて取得する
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

    // 2. ドメインアクション実行
    let command = complete_step::Command {
        step_id: StepId(input.step_id),
        completed_at: input.completed_at.map(JstDateTime::from_fixed_offset),
    };
    let trial = complete_step::run(trial, command).map_err(Error::Domain)?;

    // 3. トランザクション開始
    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    // 4. 永続化（失敗時のロールバックはヘルパー側で行う）
    // Step: Parameterには一切アクセスしないため、戻り値のために Parameter まで
    // 取得していても既存 Parameter は消失せず、書き戻されることもない
    save_trial(uow, &trial, TrialScope::Step).await?;

    // 5. コミット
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

    async fn seed_trial_with_step(uow: &mut MockUnitOfWork) -> (Trial, StepId) {
        let mut trial = Trial::new(uow.seed_project(&test_owner()).await, None, None);
        let step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let step_id = step.id().clone();
        trial.add_step(step);
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();
        (trial, step_id)
    }

    #[tokio::test]
    async fn test_execute_completes_step_successfully() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = seed_trial_with_step(&mut uow).await;

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert!(result.is_ok());
        let updated_trial = result.unwrap();
        let step = updated_trial
            .steps()
            .iter()
            .find(|s| s.id() == &step_id)
            .unwrap();
        assert!(step.is_completed());

        let saved_trial = uow
            .trial_repository()
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        let saved_step = saved_trial
            .steps()
            .iter()
            .find(|s| s.id() == &step_id)
            .unwrap();
        assert!(saved_step.is_completed());
    }

    /// Step で find/save しても、完了対象 Step に紐づく既存の Parameter が
    /// 消えないことを確認する回帰テスト
    #[tokio::test]
    async fn test_execute_with_with_steps_scope_does_not_lose_existing_parameters() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};

        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = seed_trial_with_step(&mut uow).await;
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
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;
        assert!(result.is_ok());

        let saved_trial = uow
            .trial_repository()
            .find_by_id(trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap()
            .unwrap();
        let saved_step = saved_trial
            .steps()
            .iter()
            .find(|s| s.id() == &step_id)
            .unwrap();
        assert!(saved_step.is_completed());
        assert_eq!(saved_step.parameters().len(), 1);
    }

    /// 戻り値として Parameter が要求された場合、書き込み自体は Step のまま
    /// 戻り値には Parameter が含まれることを確認する回帰テスト
    #[tokio::test]
    async fn test_execute_returns_requested_layers_when_return_scope_is_full() {
        use crate::domain::models::parameter::{Parameter, ParameterContent};

        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = seed_trial_with_step(&mut uow).await;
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
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };

        let updated = execute(&mut uow, input, TrialScope::Parameter)
            .await
            .unwrap();

        let step = updated.steps().iter().find(|s| s.id() == &step_id).unwrap();
        assert!(step.is_completed());
        assert_eq!(step.parameters().len(), 1);
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_when_trial_does_not_exist() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            owner_id: test_owner(),
            trial_id: Uuid::new_v4(),
            step_id: Uuid::new_v4(),
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(result.unwrap_err(), Error::NotFound);
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_step_not_found() {
        let mut uow = MockUnitOfWork::default();
        let (trial, _) = seed_trial_with_step(&mut uow).await;

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: Uuid::new_v4(),
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(complete_step::Error::StepNotFound)
        );
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_step_already_completed() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = seed_trial_with_step(&mut uow).await;

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };
        execute(&mut uow, input, TrialScope::Step).await.unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };
        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(complete_step::Error::StepAlreadyCompleted)
        );
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_when_trial_already_completed() {
        let mut uow = MockUnitOfWork::default();
        let (mut trial, step_id) = seed_trial_with_step(&mut uow).await;
        trial.complete(None);
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
        };

        let result = execute(&mut uow, input, TrialScope::Step).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(complete_step::Error::TrialAlreadyCompleted)
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let (trial, step_id) = seed_trial_with_step(&mut uow).await;
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            owner_id: test_owner(),
            trial_id: trial.id().0,
            step_id: step_id.0,
            completed_at: None,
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
