use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::trial::TrialId;
use crate::domain::models::user::UserId;

pub const MIN_RATING: u8 = 0;
pub const MAX_RATING: u8 = 5;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReviewerStanding {
    pub my_rating: Option<u8>,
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
