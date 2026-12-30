use async_graphql::ErrorExtensions;

use crate::domain::errors::project_error;
use crate::presentation::graphql::error::common::{conflict_error, GraphQLError, UserFacingError};
use crate::presentation::graphql::error::factory::validation_error;
use crate::use_case::project::{create_project, get_project, list_projects};

impl UserFacingError for get_project::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            get_project::Error::Accessor(e) => e.to_user_facing(),
            get_project::Error::Infrastructure(e) => {
                // インフラエラーの詳細は隠蔽
                log::error!("Infrastructure error: {}", e);
                GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
            }
        }
    }
}

impl From<get_project::Error> for async_graphql::Error {
    fn from(e: get_project::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for project_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            project_error::Error::EmptyName => validation_error("プロジェクト名を入力してください"),
            project_error::Error::NameTooLong { max, .. } => {
                validation_error(format!("{}文字以内で入力してください", max))
            }
        }
    }
}

impl UserFacingError for create_project::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            create_project::Error::Accessor(e) => e.to_user_facing(),
            create_project::Error::Domain(e) => e.to_user_facing(),
            create_project::Error::DuplicateName => {
                GraphQLError::new("同じ名前のプロジェクトが既に存在します", "DUPLICATE_ERROR")
            }
            create_project::Error::Conflict { entity, field } => conflict_error(entity, field),
            create_project::Error::Infrastructure(e) => {
                log::error!("Infrastructure error: {}", e);
                GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
            }
        }
    }
}

impl From<create_project::Error> for async_graphql::Error {
    fn from(e: create_project::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for list_projects::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            list_projects::Error::Accessor(e) => e.to_user_facing(),
            list_projects::Error::Infrastructure(e) => {
                log::error!("Infrastructure error: {}", e);
                GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
            }
        }
    }
}

impl From<list_projects::Error> for async_graphql::Error {
    fn from(e: list_projects::Error) -> Self {
        e.to_user_facing().extend()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// name 以外の一意制約違反は、リトライを促す CONFLICT として返す
    #[test]
    fn test_conflict_maps_to_conflict_code() {
        let error = create_project::Error::Conflict {
            entity: "project".to_string(),
            field: "slug".to_string(),
        }
        .to_user_facing();

        assert_eq!(
            error,
            GraphQLError::new("他の操作と競合しました。もう一度お試しください", "CONFLICT")
        );
    }

    #[test]
    fn test_domain_error_delegates_to_variant_conversion() {
        assert_eq!(
            create_project::Error::Domain(project_error::Error::EmptyName).to_user_facing(),
            GraphQLError::new("プロジェクト名を入力してください", "VALIDATION_ERROR")
        );
    }

    #[test]
    fn test_duplicate_name_still_maps_to_duplicate_error() {
        assert_eq!(
            create_project::Error::DuplicateName.to_user_facing(),
            GraphQLError::new("同じ名前のプロジェクトが既に存在します", "DUPLICATE_ERROR")
        );
    }
}
