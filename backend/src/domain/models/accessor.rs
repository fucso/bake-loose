use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::errors::accessor_error::Error;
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

    pub fn require_login(&self) -> Result<&User, Error> {
        self.user().ok_or(Error::NotLoggedIn)
    }

    pub fn require_browser_id(&self) -> Result<BrowserId, Error> {
        self.browser_id.ok_or(Error::MissingBrowserId)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logged_in_accessor_passes_require_login() {
        let user = User::new();
        let accessor = Accessor::logged_in(user.clone(), None);

        assert_eq!(accessor.require_login(), Ok(&user));
    }

    #[test]
    fn test_guest_fails_require_login_even_with_browser_id() {
        let accessor = Accessor::guest(Some(BrowserId(Uuid::new_v4())));

        assert_eq!(accessor.require_login(), Err(Error::NotLoggedIn));
    }

    #[test]
    fn test_require_browser_id() {
        let browser_id = BrowserId(Uuid::new_v4());

        assert_eq!(
            Accessor::guest(Some(browser_id)).require_browser_id(),
            Ok(browser_id)
        );
        assert_eq!(
            Accessor::logged_in(User::new(), None).require_browser_id(),
            Err(Error::MissingBrowserId)
        );
    }
}
