use std::collections::HashMap;

use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::{ReviewTally, TrialReview};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait TrialReviewRepository: Send + Sync {
    /// 同じ Trial に同じユーザーのレビューがあれば、星とブラウザの識別子を上書きする。
    /// 同時に保存しても 1 件にしかならない
    async fn save(&self, review: &TrialReview) -> Result<(), RepositoryError>;

    /// `owner_id` が所有する Trial だけを対象にし、`owner_id` 自身のレビューとそれ以外に分けて集計する。
    /// レビューのない Trial はキーに含めない
    async fn tally_by_trials(
        &self,
        trial_ids: &[TrialId],
        owner_id: &UserId,
    ) -> Result<HashMap<TrialId, ReviewTally>, RepositoryError>;
}
