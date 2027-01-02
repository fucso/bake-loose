use std::collections::HashMap;

use crate::domain::models::trial::review_summary::ReviewTally;
use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::TrialReview;
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait TrialReviewRepository: Send + Sync {
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError>;

    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<HashMap<TrialId, ReviewTally>, RepositoryError>;
}
