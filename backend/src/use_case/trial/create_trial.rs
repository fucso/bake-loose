use uuid::Uuid;

use crate::domain::actions::trial::create_trial;
use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::review_summary::ReviewSummary;
use crate::domain::models::user::User;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::trial_review::attach_summaries::{ReviewSummaryRequest, TrialWithSummary};

use super::save_trial;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub user: User,
    pub project_id: Uuid,
    pub name: Option<String>,
    pub memo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    ProjectNotFound,
    Domain(create_trial::Error),
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            // trials の外部キーは project_id のみなので参照先は必ず Project
            RepositoryError::NotFound { .. } => Error::ProjectNotFound,
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    input: Input,
    summary: ReviewSummaryRequest,
) -> Result<TrialWithSummary, Error> {
    let project_id = ProjectId(input.project_id);
    match uow
        .project_repository()
        .find_by_id(&project_id, input.user.id())
        .await
    {
        Ok(Some(_)) => {}
        Ok(None) => return Err(Error::ProjectNotFound),
        Err(e) => return Err(Error::Infrastructure(format!("{:?}", e))),
    }

    let command = create_trial::Command {
        project_id,
        name: input.name,
        memo: input.memo,
    };
    let trial = create_trial::run(command).map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    // 新規作成した Trial は下位レイヤーが空なので return_scope は不要。
    // 既存の集約を返すユースケースでは return_scope が必須（.claude/rules/backend/repository.md）
    save_trial(uow, &trial).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    // 作成直後の Trial にはレビューが無いため、集計の問い合わせは不要
    let review_summary = (summary == ReviewSummaryRequest::Include).then(ReviewSummary::default);

    Ok(TrialWithSummary {
        trial,
        review_summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::user::UserId;
    use crate::ports::scope::trial_scope::TrialScope;
    use crate::ports::trial_repository::TrialRepository;
    use crate::use_case::test::{test_owner, test_user, MockUnitOfWork};

    async fn seed_project(uow: &mut MockUnitOfWork) -> ProjectId {
        uow.seed_project(&test_owner()).await
    }

    #[tokio::test]
    async fn test_execute_returns_project_not_found_for_project_owned_by_another_user() {
        let mut uow = MockUnitOfWork::default();
        let other_owner = UserId::new();
        let project_id = uow.seed_project(&other_owner).await;
        let input = Input {
            user: test_user(),
            project_id: project_id.0,
            name: None,
            memo: None,
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert_eq!(result.unwrap_err(), Error::ProjectNotFound);
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_execute_creates_trial_successfully() {
        let mut uow = MockUnitOfWork::default();
        let project_id = seed_project(&mut uow).await;
        let input = Input {
            user: test_user(),
            project_id: project_id.0,
            name: Some("焼成温度検証".to_string()),
            memo: Some("初回".to_string()),
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert!(result.is_ok());
        let trial = result.unwrap();
        assert_eq!(trial.trial.project_id(), &project_id);
        assert_eq!(trial.trial.name(), Some("焼成温度検証"));
        assert_eq!(trial.trial.memo(), Some("初回"));

        let saved_trial = uow
            .trial_repository()
            .find_by_id(trial.trial.id(), &test_owner(), TrialScope::Parameter)
            .await
            .unwrap();
        assert!(saved_trial.is_some());
    }

    #[tokio::test]
    async fn test_execute_allows_no_name_and_memo() {
        let mut uow = MockUnitOfWork::default();
        let project_id = seed_project(&mut uow).await;
        let input = Input {
            user: test_user(),
            project_id: project_id.0,
            name: None,
            memo: None,
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert!(result.is_ok());
        let trial = result.unwrap();
        assert_eq!(trial.trial.name(), None);
        assert_eq!(trial.trial.memo(), None);
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let project_id = seed_project(&mut uow).await;
        // テストデータ投入後に永続化だけを失敗させる
        uow.fail_save();
        let input = Input {
            user: test_user(),
            project_id: project_id.0,
            name: Some("焼成温度検証".to_string()),
            memo: None,
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }

    /// 保存時の外部キー違反（Project の並行削除）は ProjectNotFound として返す
    #[tokio::test]
    async fn test_execute_returns_project_not_found_when_save_violates_foreign_key() {
        let mut uow = MockUnitOfWork::default();
        let project_id = seed_project(&mut uow).await;
        uow.fail_save_with(RepositoryError::NotFound {
            entity: "project".to_string(),
            id: "unknown".to_string(),
        });
        let input = Input {
            user: test_user(),
            project_id: project_id.0,
            name: None,
            memo: None,
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert_eq!(result.unwrap_err(), Error::ProjectNotFound);
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_execute_returns_project_not_found_for_non_existent_project() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            user: test_user(),
            project_id: Uuid::new_v4(),
            name: Some("焼成温度検証".to_string()),
            memo: None,
        };

        let result = execute(&mut uow, input, ReviewSummaryRequest::Skip).await;

        assert_eq!(result, Err(Error::ProjectNotFound));
    }
}
