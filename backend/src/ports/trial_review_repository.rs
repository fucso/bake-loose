use std::collections::HashMap;

use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::{ReviewTally, Reviewer, ReviewerStanding, TrialReview};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestSaveOutcome {
    Saved,
    /// 同じブラウザからログイン中につけたレビューがあるため、保存しなかった
    BlockedByLoggedInReview,
}

#[async_trait::async_trait]
pub trait TrialReviewRepository: Send + Sync {
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError>;

    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<HashMap<TrialId, ReviewTally>, RepositoryError>;

    /// `user_id` のないレビュー専用。同じ Trial に、同じブラウザからのログイン中のレビューがあれば保存しない。
    /// 確認と保存は 1 つの操作で行い、同時に投稿されても確認をすり抜けない。
    async fn save_guest(&self, review: &TrialReview) -> Result<GuestSaveOutcome, RepositoryError>;

    async fn standing(
        &self,
        trial_id: &TrialId,
        reviewer: &Reviewer,
    ) -> Result<ReviewerStanding, RepositoryError>;
}
