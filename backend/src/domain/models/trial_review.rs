use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::trial::TrialId;
use crate::domain::models::user::UserId;

pub const OWN_REVIEW_WEIGHT: i64 = 2;

pub const MIN_RATING: i32 = 0;
pub const MAX_RATING: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrialReviewId(pub Uuid);

impl TrialReviewId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for TrialReviewId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BrowserId(pub Uuid);

/// 共有リンクからレビューする人。ログイン中でも、重複防止と後の紐づけのためにブラウザの識別子を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reviewer {
    LoggedIn {
        user_id: UserId,
        browser_id: BrowserId,
    },
    Guest {
        browser_id: BrowserId,
    },
}

impl Reviewer {
    pub fn user_id(&self) -> Option<&UserId> {
        match self {
            Reviewer::LoggedIn { user_id, .. } => Some(user_id),
            Reviewer::Guest { .. } => None,
        }
    }

    pub fn browser_id(&self) -> BrowserId {
        match self {
            Reviewer::LoggedIn { browser_id, .. } | Reviewer::Guest { browser_id } => *browser_id,
        }
    }
}

/// ある Trial に対するレビューする人自身の状況
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewerStanding {
    pub my_rating: Option<u8>,
    /// 同じブラウザからログイン中につけたレビューがあり、未ログインでは変更できない
    pub requires_login: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialReview {
    id: TrialReviewId,
    trial_id: TrialId,
    user_id: Option<UserId>,
    browser_id: BrowserId,
    rating: u8,
}

impl TrialReview {
    pub fn new(
        trial_id: TrialId,
        user_id: Option<UserId>,
        browser_id: BrowserId,
        rating: u8,
    ) -> Self {
        Self {
            id: TrialReviewId::new(),
            trial_id,
            user_id,
            browser_id,
            rating,
        }
    }

    pub fn from_raw(
        id: TrialReviewId,
        trial_id: TrialId,
        user_id: Option<UserId>,
        browser_id: BrowserId,
        rating: u8,
    ) -> Self {
        Self {
            id,
            trial_id,
            user_id,
            browser_id,
            rating,
        }
    }

    pub fn id(&self) -> &TrialReviewId {
        &self.id
    }

    pub fn trial_id(&self) -> &TrialId {
        &self.trial_id
    }

    pub fn user_id(&self) -> Option<&UserId> {
        self.user_id.as_ref()
    }

    pub fn browser_id(&self) -> &BrowserId {
        &self.browser_id
    }

    pub fn rating(&self) -> u8 {
        self.rating
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewTally {
    pub my_rating: Option<u8>,
    pub others_count: i64,
    pub others_rating_sum: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReviewSummary {
    pub my_rating: Option<u8>,
    pub others_count: i64,
    pub weighted_average: Option<f64>,
}

impl ReviewSummary {
    pub fn from_tally(tally: ReviewTally) -> Self {
        let (own_sum, own_weight) = match tally.my_rating {
            Some(rating) => (i64::from(rating) * OWN_REVIEW_WEIGHT, OWN_REVIEW_WEIGHT),
            None => (0, 0),
        };
        let weight = own_weight + tally.others_count;
        let weighted_average =
            (weight > 0).then(|| (own_sum + tally.others_rating_sum) as f64 / weight as f64);

        Self {
            my_rating: tally.my_rating,
            others_count: tally.others_count,
            weighted_average,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(my: Option<u8>, count: i64, sum: i64) -> ReviewTally {
        ReviewTally {
            my_rating: my,
            others_count: count,
            others_rating_sum: sum,
        }
    }

    #[test]
    fn test_own_review_counts_as_two_others() {
        let summary = ReviewSummary::from_tally(tally(Some(5), 4, 12));
        assert_eq!(summary.others_count, 4);
        assert_eq!(summary.weighted_average, Some(22.0 / 6.0));
    }

    #[test]
    fn test_only_own_review_returns_own_rating() {
        let summary = ReviewSummary::from_tally(tally(Some(4), 0, 0));
        assert_eq!(summary.my_rating, Some(4));
        assert_eq!(summary.weighted_average, Some(4.0));
    }

    #[test]
    fn test_only_others_returns_their_plain_average() {
        let summary = ReviewSummary::from_tally(tally(None, 3, 10));
        assert_eq!(summary.my_rating, None);
        assert_eq!(summary.weighted_average, Some(10.0 / 3.0));
    }

    #[test]
    fn test_no_reviews_returns_none() {
        let summary = ReviewSummary::from_tally(tally(None, 0, 0));
        assert_eq!(summary, ReviewSummary::default());
        assert_eq!(summary.weighted_average, None);
    }

    #[test]
    fn test_own_zero_stars_is_distinct_from_unreviewed() {
        let summary = ReviewSummary::from_tally(tally(Some(0), 2, 10));
        assert_eq!(summary.my_rating, Some(0));
        assert_eq!(summary.weighted_average, Some(10.0 / 4.0));
    }
}
