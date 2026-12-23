use std::collections::HashMap;

use async_graphql::dataloader::Loader;
use async_graphql::ErrorExtensions;
use sqlx::PgPool;

use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::ReviewSummary;
use crate::domain::models::user::UserId;
use crate::presentation::graphql::error::UserFacingError;
use crate::repository::PgUnitOfWork;
use crate::use_case::trial_review::summarize_reviews;

/// Trial の一覧で Trial ごとにクエリが走らないよう、同じ時点で要求された集計を 1 回の問い合わせにまとめる。
/// キャッシュは持たない（リクエストをまたいで古い集計を返さないため）
pub struct ReviewSummaryLoader {
    pool: PgPool,
}

impl ReviewSummaryLoader {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl Loader<(UserId, TrialId)> for ReviewSummaryLoader {
    type Value = ReviewSummary;
    type Error = async_graphql::Error;

    async fn load(
        &self,
        keys: &[(UserId, TrialId)],
    ) -> Result<HashMap<(UserId, TrialId), Self::Value>, Self::Error> {
        let mut by_owner: HashMap<&UserId, Vec<TrialId>> = HashMap::new();
        for (owner, trial_id) in keys {
            by_owner.entry(owner).or_default().push(trial_id.clone());
        }

        let mut result = HashMap::new();
        for (owner, trial_ids) in by_owner {
            let mut uow = PgUnitOfWork::new(self.pool.clone());
            let summaries = summarize_reviews::execute(&mut uow, owner, &trial_ids)
                .await
                .map_err(|e| e.to_user_facing().extend())?;
            for (trial_id, summary) in summaries {
                result.insert((owner.clone(), trial_id), summary);
            }
        }
        Ok(result)
    }
}
