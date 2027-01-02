use crate::domain::actions::project::create_project;
use crate::domain::errors::accessor_error;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::project::Project;
use crate::domain::validators::accessor::accessor_validator;
use crate::ports::error::RepositoryError;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::unit_of_work::UnitOfWork;
use crate::use_case::project::save_project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub accessor: Accessor,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    Domain(create_project::Error),
    DuplicateName,
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            // 競合ウィンドウで DB が検出した名前重複は DuplicateName に寄せる。
            // 別の一意制約が増えても誤表示しないよう field で絞り込み、畳む前にログへ残す。
            RepositoryError::Conflict {
                ref entity,
                ref field,
            } if field == "owner_id_name" => {
                log::warn!("Conflict folded into DuplicateName: {}.{}", entity, field);
                Error::DuplicateName
            }
            // 制約名が取得できず field が "unknown" の場合もここに落ち、リトライを促す競合になる。
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub async fn execute<U: UnitOfWork>(uow: &mut U, input: Input) -> Result<Project, Error> {
    let user = accessor_validator::require_login(&input.accessor).map_err(Error::Accessor)?;
    if uow
        .project_repository()
        .exists_by_name(user.id(), &input.name)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?
    {
        return Err(Error::DuplicateName);
    }

    let command = create_project::Command {
        owner_id: user.id().clone(),
        name: input.name,
    };
    let project = create_project::run(command).map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_project(uow, &project).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::actions::project::create_project;
    use crate::domain::models::user::UserId;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};

    #[tokio::test]
    async fn test_execute_creates_project_successfully() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            accessor: test_accessor(),
            name: "新規プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert!(result.is_ok());
        let project = result.unwrap();
        assert_eq!(project.name(), "新規プロジェクト");

        let saved_project = uow
            .project_repository()
            .find_by_id(project.id(), &test_owner())
            .await
            .unwrap();
        assert!(saved_project.is_some());
    }

    #[tokio::test]
    async fn test_execute_returns_duplicate_error_when_name_exists() {
        let mut uow = MockUnitOfWork::default();

        let existing_project = Project::new(test_owner(), "既存プロジェクト".to_string());
        uow.project_repository()
            .save(&existing_project)
            .await
            .unwrap();

        let input = Input {
            accessor: test_accessor(),
            name: "既存プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), Error::DuplicateName);
    }

    #[tokio::test]
    async fn test_execute_allows_same_name_for_another_owner() {
        let mut uow = MockUnitOfWork::default();
        let other = Project::new(UserId::new(), "共通の名前".to_string());
        uow.project_repository().save(&other).await.unwrap();
        let input = Input {
            accessor: test_accessor(),
            name: "共通の名前".to_string(),
        };

        let project = execute(&mut uow, input).await.unwrap();

        assert_eq!(project.owner_id(), &test_owner());
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_for_empty_name() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            accessor: test_accessor(),
            name: "".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            Error::Domain(create_project::Error::EmptyName)
        );
    }

    #[tokio::test]
    async fn test_execute_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        uow.fail_save();
        let input = Input {
            accessor: test_accessor(),
            name: "新規プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_execute_returns_duplicate_name_when_save_violates_unique_constraint() {
        let mut uow = MockUnitOfWork::default();
        uow.fail_save_with(RepositoryError::Conflict {
            entity: "project".to_string(),
            field: "owner_id_name".to_string(),
        });
        let input = Input {
            accessor: test_accessor(),
            name: "新規プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(result.unwrap_err(), Error::DuplicateName);
        assert_eq!(uow.rollback_count(), 1);
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }

    /// name 以外の一意制約違反は DuplicateName に畳まず Conflict として扱う
    /// 将来別の一意制約が増えても「名前が重複」と誤表示しないこと。
    #[tokio::test]
    async fn test_execute_does_not_map_non_name_conflict_to_duplicate_name() {
        let mut uow = MockUnitOfWork::default();
        uow.fail_save_with(RepositoryError::Conflict {
            entity: "project".to_string(),
            field: "slug".to_string(),
        });
        let input = Input {
            accessor: test_accessor(),
            name: "新規プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Conflict {
                entity: "project".to_string(),
                field: "slug".to_string(),
            }
        );
    }

    /// 制約名が取得できず field が "unknown" になった競合も Conflict として扱う
    /// 判別できない以上 DuplicateName とは言い切れないため、リトライを促す競合に倒す。
    #[tokio::test]
    async fn test_execute_maps_unknown_field_conflict_to_conflict() {
        let mut uow = MockUnitOfWork::default();
        uow.fail_save_with(RepositoryError::Conflict {
            entity: "project".to_string(),
            field: "unknown".to_string(),
        });
        let input = Input {
            accessor: test_accessor(),
            name: "新規プロジェクト".to_string(),
        };

        let result = execute(&mut uow, input).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Conflict {
                entity: "project".to_string(),
                field: "unknown".to_string(),
            }
        );
    }

    #[tokio::test]
    async fn test_execute_returns_domain_error_for_too_long_name() {
        let mut uow = MockUnitOfWork::default();
        let long_name = "a".repeat(101);
        let input = Input {
            accessor: test_accessor(),
            name: long_name,
        };

        let result = execute(&mut uow, input).await;

        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            Error::Domain(create_project::Error::NameTooLong {
                max: 100,
                actual: 101
            })
        );
    }
}
