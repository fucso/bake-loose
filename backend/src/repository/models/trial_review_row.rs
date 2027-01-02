use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::models::accessor::BrowserId;
use crate::domain::models::trial::review_summary::ReviewTally;
use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::{TrialReview, TrialReviewId};
use crate::domain::models::user::UserId;

#[derive(Debug, FromRow)]
pub struct TrialReviewRow {
    pub id: Uuid,
    pub trial_id: Uuid,
    pub user_id: Option<Uuid>,
    pub browser_id: Uuid,
    pub rating: i16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<TrialReviewRow> for TrialReview {
    fn from(row: TrialReviewRow) -> Self {
        TrialReview::from_raw(
            TrialReviewId(row.id),
            TrialId(row.trial_id),
            row.user_id.map(UserId),
            BrowserId(row.browser_id),
            row.rating as u8,
        )
    }
}

#[derive(Debug, FromRow)]
pub struct TrialTallyRow {
    pub trial_id: Uuid,
    pub my_rating: Option<i16>,
    pub others_count: i64,
    pub others_rating_sum: i64,
}

impl From<&TrialTallyRow> for ReviewTally {
    fn from(row: &TrialTallyRow) -> Self {
        ReviewTally {
            my_rating: row.my_rating.map(|r| r as u8),
            others_count: row.others_count,
            others_rating_sum: row.others_rating_sum,
        }
    }
}
