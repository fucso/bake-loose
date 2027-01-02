use crate::domain::errors::accessor_error;
use crate::presentation::graphql::error::common::{GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::validation_error;

impl UserFacingError for accessor_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            accessor_error::Error::NotLoggedIn => {
                GraphQLError::new("ログインが必要です", "UNAUTHENTICATED")
            }
            accessor_error::Error::MissingBrowserId => {
                validation_error("ブラウザの識別子（UUID）が必要です")
            }
        }
    }
}
