use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::errors::user_error::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(pub Uuid);

impl UserId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for UserId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BrowserId(pub Uuid);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UserStatus {
    LoggedIn(UserId),
    Guest,
}

/// 操作の呼び出し元。ログインしていてもいなくても、この型で扱う
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    status: UserStatus,
    browser_id: Option<BrowserId>,
}

impl User {
    pub fn logged_in(id: UserId, browser_id: Option<BrowserId>) -> Self {
        Self {
            status: UserStatus::LoggedIn(id),
            browser_id,
        }
    }

    pub fn guest(browser_id: Option<BrowserId>) -> Self {
        Self {
            status: UserStatus::Guest,
            browser_id,
        }
    }

    pub fn id(&self) -> Option<&UserId> {
        match &self.status {
            UserStatus::LoggedIn(id) => Some(id),
            UserStatus::Guest => None,
        }
    }

    pub fn browser_id(&self) -> Option<BrowserId> {
        self.browser_id
    }

    pub fn require_login(&self) -> Result<&UserId, Error> {
        self.id().ok_or(Error::NotLoggedIn)
    }

    pub fn require_browser_id(&self) -> Result<BrowserId, Error> {
        self.browser_id.ok_or(Error::MissingBrowserId)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logged_in_user_passes_require_login() {
        let id = UserId::new();
        let user = User::logged_in(id.clone(), None);

        assert_eq!(user.require_login(), Ok(&id));
    }

    #[test]
    fn test_guest_fails_require_login_even_with_browser_id() {
        let user = User::guest(Some(BrowserId(Uuid::new_v4())));

        assert_eq!(user.require_login(), Err(Error::NotLoggedIn));
    }

    #[test]
    fn test_require_browser_id() {
        let browser_id = BrowserId(Uuid::new_v4());

        assert_eq!(
            User::guest(Some(browser_id)).require_browser_id(),
            Ok(browser_id)
        );
        assert_eq!(
            User::logged_in(UserId::new(), None).require_browser_id(),
            Err(Error::MissingBrowserId)
        );
    }
}
