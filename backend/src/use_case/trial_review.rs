pub mod rate_trial;
pub mod summarize_reviews;

use crate::domain::models::trial_review::TrialReview;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

/// save() の判定前にリポジトリを drop しないと rollback() 内の `Arc::try_unwrap` が失敗し、
/// ROLLBACK が発行されない。ブロックで生存範囲を閉じる形をここに集約する。
pub(crate) async fn save_review<U: UnitOfWork>(
    uow: &mut U,
    review: &TrialReview,
) -> Result<(), RepositoryError> {
    let save_result = {
        let repo = uow.trial_review_repository();
        repo.save(review).await
    };

    rollback_on_error(uow, save_result).await
}
