use crate::domain::errors::accessor_error::Error;
use crate::domain::models::accessor::{Accessor, BrowserId};
use crate::domain::models::user::User;

pub fn require_login(accessor: &Accessor) -> Result<&User, Error> {
    accessor.user().ok_or(Error::NotLoggedIn)
}

pub fn require_browser_id(accessor: &Accessor) -> Result<BrowserId, Error> {
    accessor.browser_id().ok_or(Error::MissingBrowserId)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_require_login_ok_when_logged_in() {
        let user = User::new();
        let accessor = Accessor::logged_in(user.clone(), None);

        assert_eq!(require_login(&accessor), Ok(&user));
    }

    #[test]
    fn test_require_login_err_for_guest_even_with_browser_id() {
        let accessor = Accessor::guest(Some(BrowserId(Uuid::new_v4())));

        assert_eq!(require_login(&accessor), Err(Error::NotLoggedIn));
    }

    #[test]
    fn test_require_browser_id_ok_when_present() {
        let browser_id = BrowserId(Uuid::new_v4());

        for accessor in [
            Accessor::guest(Some(browser_id)),
            Accessor::logged_in(User::new(), Some(browser_id)),
        ] {
            assert_eq!(require_browser_id(&accessor), Ok(browser_id));
        }
    }

    #[test]
    fn test_require_browser_id_err_when_missing() {
        for accessor in [
            Accessor::guest(None),
            Accessor::logged_in(User::new(), None),
        ] {
            assert_eq!(require_browser_id(&accessor), Err(Error::MissingBrowserId));
        }
    }
}
