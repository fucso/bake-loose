use crate::domain::errors::user_error;
use crate::presentation::graphql::error::common::{GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::validation_error;

impl UserFacingError for user_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            user_error::Error::NotLoggedIn => {
                GraphQLError::new("ログインが必要です", "UNAUTHENTICATED")
            }
            user_error::Error::MissingBrowserId => {
                validation_error("ブラウザの識別子（UUID）が必要です")
            }
        }
    }
}
