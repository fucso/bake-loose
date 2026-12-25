use async_graphql::ErrorExtensions;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphQLError {
    message: String,
    code: String,
}

impl GraphQLError {
    pub fn new(message: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: code.into(),
        }
    }
}

impl ErrorExtensions for GraphQLError {
    fn extend(&self) -> async_graphql::Error {
        async_graphql::Error::new(self.message.clone()).extend_with(|_err, e| {
            e.set("code", self.code.clone());
        })
    }
}

pub trait UserFacingError {
    fn to_user_facing(&self) -> GraphQLError;
}

pub fn internal_error(e: &str) -> GraphQLError {
    log::error!("Infrastructure error: {}", e);
    GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
}

pub fn missing_after_use_case(context: &str) -> async_graphql::Error {
    log::error!("{context}");
    GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR").extend()
}

/// 一意制約違反など並行操作による競合。リトライで解消し得るため CONFLICT として返す。
/// 詳細はユーザーに見せず、競合の追跡用にログにのみ残す。
pub fn conflict_error(entity: &str, field: &str) -> GraphQLError {
    log::warn!("Conflict: {}.{}", entity, field);
    GraphQLError::new("他の操作と競合しました。もう一度お試しください", "CONFLICT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conflict_error_returns_conflict_code() {
        assert_eq!(
            conflict_error("step", "trial_id_position"),
            GraphQLError::new("他の操作と競合しました。もう一度お試しください", "CONFLICT")
        );
    }
}
