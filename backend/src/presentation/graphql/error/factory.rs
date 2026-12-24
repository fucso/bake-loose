use crate::presentation::graphql::error::common::GraphQLError;

fn graphql_error(status: &str, message: impl Into<String>) -> GraphQLError {
    GraphQLError::new(message, status)
}

pub fn validation_error(message: impl Into<String>) -> GraphQLError {
    graphql_error("VALIDATION_ERROR", message)
}

pub fn not_found(resource: &str) -> GraphQLError {
    graphql_error(
        "NOT_FOUND",
        format!("指定された{}が見つかりません", resource),
    )
}

/// 詳細はクライアントに返さず、ログにだけ残す
pub fn internal_error(e: &str) -> GraphQLError {
    log::error!("Infrastructure error: {}", e);
    graphql_error("INTERNAL_ERROR", "内部エラーが発生しました")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validation_error_returns_validation_error_code() {
        assert_eq!(
            validation_error("Step名を入力してください"),
            GraphQLError::new("Step名を入力してください", "VALIDATION_ERROR")
        );
    }

    #[test]
    fn test_not_found_formats_resource_into_message() {
        assert_eq!(
            not_found("Step"),
            GraphQLError::new("指定されたStepが見つかりません", "NOT_FOUND")
        );
    }
}
