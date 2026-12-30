use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::user::{User, UserId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BrowserId(pub Uuid);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessorStatus {
    LoggedIn(User),
    Guest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accessor {
    status: AccessorStatus,
    browser_id: Option<BrowserId>,
}

impl Accessor {
    pub fn logged_in(user: User, browser_id: Option<BrowserId>) -> Self {
        Self {
            status: AccessorStatus::LoggedIn(user),
            browser_id,
        }
    }

    pub fn guest(browser_id: Option<BrowserId>) -> Self {
        Self {
            status: AccessorStatus::Guest,
            browser_id,
        }
    }

    pub fn user(&self) -> Option<&User> {
        match &self.status {
            AccessorStatus::LoggedIn(user) => Some(user),
            AccessorStatus::Guest => None,
        }
    }

    pub fn user_id(&self) -> Option<&UserId> {
        self.user().map(User::id)
    }

    pub fn browser_id(&self) -> Option<BrowserId> {
        self.browser_id
    }
}
