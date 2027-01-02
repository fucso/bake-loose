use std::collections::HashMap;

use crate::domain::models::accessor::{Accessor, BrowserId};
use crate::domain::models::trial::review_summary::ReviewTally;
use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::TrialReview;
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestSaveOutcome {
    Saved,
    BlockedByLoggedInReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewerStanding {
    pub my_rating: Option<u8>,
    pub requires_login: bool,
}

#[async_trait::async_trait]
pub trait TrialReviewRepository: Send + Sync {
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError>;

    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<HashMap<TrialId, ReviewTally>, RepositoryError>;

    async fn save_guest(&self, review: &TrialReview) -> Result<GuestSaveOutcome, RepositoryError>;

    async fn standing(
        &self,
        trial_id: &TrialId,
        accessor: &Accessor,
    ) -> Result<ReviewerStanding, RepositoryError>;

    async fn has_guest_reviews_from_browser(
        &self,
        browser_id: &BrowserId,
    ) -> Result<bool, RepositoryError>;

    /// ブラウザの未ログインのレビューを、すべての Trial についてユーザーのものにする。
    /// 同じ Trial にユーザーのレビューがあるときは、そちらを残して未ログインのレビューを消す。
    /// ユーザーに紐づいたレビューは動かさない。
    async fn claim_guest_reviews(
        &self,
        browser_id: &BrowserId,
        user_id: &UserId,
    ) -> Result<(), RepositoryError>;
}
