use crate::domain::models::trial_review::BrowserId;
use crate::domain::models::user::UserId;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

#[derive(Debug)]
pub enum Error {
    Infrastructure(String),
}

fn infrastructure(e: impl std::fmt::Debug) -> Error {
    Error::Infrastructure(format!("{:?}", e))
}

/// 紐づけるレビューがないときは、トランザクションを開かず何も書かない
pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    user_id: &UserId,
    browser_id: &BrowserId,
) -> Result<(), Error> {
    let has_guest_reviews = uow
        .trial_review_repository()
        .has_guest_reviews(browser_id)
        .await
        .map_err(infrastructure)?;
    if !has_guest_reviews {
        return Ok(());
    }

    uow.begin().await.map_err(infrastructure)?;
    claim(uow, user_id, browser_id)
        .await
        .map_err(infrastructure)?;
    uow.commit().await.map_err(infrastructure)
}

/// リポジトリを drop してからロールバックする理由は `use_case::trial::save_trial` と同じ
async fn claim<U: UnitOfWork>(
    uow: &mut U,
    user_id: &UserId,
    browser_id: &BrowserId,
) -> Result<(), RepositoryError> {
    let result = {
        let repo = uow.trial_review_repository();
        repo.claim_guest_reviews(browser_id, user_id).await
    };

    rollback_on_error(uow, result).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_case::test::MockUnitOfWork;
    use uuid::Uuid;

    #[tokio::test]
    async fn test_writes_nothing_without_guest_reviews() {
        let mut uow = MockUnitOfWork::default();

        execute(&mut uow, &UserId::new(), &BrowserId(Uuid::new_v4()))
            .await
            .unwrap();

        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_rolls_back_when_claim_fails() {
        let mut uow = MockUnitOfWork::default();
        let browser_id = BrowserId(Uuid::new_v4());
        uow.seed_guest_review(&browser_id, 3).await;
        uow.fail_save();

        let result = execute(&mut uow, &UserId::new(), &browser_id).await;

        assert!(result.is_err());
        assert_eq!(uow.rollback_success_count(), 1);
    }
}
