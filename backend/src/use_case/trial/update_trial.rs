//! update_trial ユースケース
//!
//! trial_id で Trial を取得し update_trial ドメインアクションを適用・保存する。

use uuid::Uuid;

use crate::domain::actions::trial::update_trial;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{read_scope_for_write, save_trial};

/// name/memo は `None`: 変更なし / `Some(None)`: クリア / `Some(Some(v))`: 設定。
pub struct Input {
    pub owner_id: UserId,
    pub trial_id: Uuid,
    pub name: Option<Option<String>>,
    pub memo: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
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
    // 1. Trial を取得
    // 書き込むのは name/memo のみ（Trial）だが、戻り値として要求された
    // レイヤーは併せて取得する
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

    // 2. ドメインアクション実行
    let command = update_trial::Command {
        name: input.name,
        memo: input.memo,
    };
    let updated = update_trial::run(trial, command).map_err(Error::Domain)?;

    // 3. トランザクション開始
    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    // 4. 永続化（失敗時のロールバックはヘルパー側で行う）
    // Trial: Step/Parameterには一切アクセスしないため、戻り値のために
    // 下位レイヤーまで取得していても、それが DB へ書き戻されることはない
    save_trial(uow, &updated, TrialScope::Trial).await?;

    // 5. コミット
    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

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
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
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

    /// Trial で find/save しても、対象 Trial に紐づく既存の Step/Parameter が
    /// 消えないことを確認する回帰テスト（Issue #64 の主目的）
    #[tokio::test]
    async fn test_execute_with_trial_only_scope_does_not_lose_existing_steps_and_parameters() {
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
        let step_id = step.id().clone();
        trial.add_step(step);
        let trial_id = trial.id().clone();
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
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

    /// 戻り値として Step/Parameter が要求された場合、書き込み自体は Trial のまま
    /// 戻り値には下位レイヤーが含まれることを確認する
    /// （部分スコープの write が GraphQL レスポンスから Step を消す退行の回帰テスト）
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
            owner_id: test_owner(),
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
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let input = Input {
            owner_id: test_owner(),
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
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();

        let input = Input {
            owner_id: test_owner(),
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
