use crate::presentation::graphql::error::common::{conflict_error, GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::not_found;
use crate::use_case::shared_trial::Error;

impl UserFacingError for Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            Error::Accessor(e) => e.to_user_facing(),
            Error::NotFound => not_found("Trial"),
            Error::Domain(e) => e.to_user_facing(),
            Error::LoginRequired => GraphQLError::new(
                "この Trial はレビュー済みです。変更するにはログインしてください",
                "REVIEWED_LOGIN_REQUIRED",
            ),
            Error::Conflict { entity, field } => conflict_error(entity, field),
            Error::Infrastructure(e) => {
                log::error!("Infrastructure error: {}", e);
                GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
            }
        }
    }
}
