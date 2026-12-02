//! Project 関連のユースケースエラー -> GraphQL エラー変換

use async_graphql::ErrorExtensions;

use crate::domain::errors::project_error;
use crate::presentation::graphql::error::common::{conflict_error, GraphQLError, UserFacingError};
use crate::use_case::project::{create_project, get_project, list_projects};

impl UserFacingError for get_project::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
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

/// project ドメインエラーの変換は variant ごとにここで一度だけ定義する
///
/// ワイルドカードを置かないことで、variant を追加したときに変換漏れがコンパイルエラーになる。
/// 各ユースケースエラーの変換は `Domain(e) => e.to_user_facing()` で委譲する。
impl UserFacingError for project_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            project_error::Error::EmptyName => {
                GraphQLError::new("プロジェクト名を入力してください", "VALIDATION_ERROR")
            }
            project_error::Error::NameTooLong { max, .. } => GraphQLError::new(
                format!("{}文字以内で入力してください", max),
                "VALIDATION_ERROR",
            ),
        }
    }
}

impl UserFacingError for create_project::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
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

    /// name 以外の一意制約違反は CONFLICT として返す
    ///
    /// 以前は Infrastructure に畳まれて INTERNAL_ERROR になっていたが、
    /// DB が検出した制約違反はサーバー内部の障害ではないため、
    /// Trial 側と同じくリトライを促す CONFLICT に揃える。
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

    /// ドメインエラーは variant ごとの変換に委譲される
    #[test]
    fn test_domain_error_delegates_to_variant_conversion() {
        assert_eq!(
            create_project::Error::Domain(project_error::Error::EmptyName).to_user_facing(),
            GraphQLError::new("プロジェクト名を入力してください", "VALIDATION_ERROR")
        );
    }

    /// 名前の重複は従来どおり DUPLICATE_ERROR のまま
    #[test]
    fn test_duplicate_name_still_maps_to_duplicate_error() {
        assert_eq!(
            create_project::Error::DuplicateName.to_user_facing(),
            GraphQLError::new("同じ名前のプロジェクトが既に存在します", "DUPLICATE_ERROR")
        );
    }
}
