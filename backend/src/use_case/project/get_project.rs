use crate::domain::errors::accessor_error;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::project::{Project, ProjectId};
use crate::domain::validators::accessor::accessor_validator;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::UnitOfWork;

#[derive(Debug)]
pub enum Error {
    Accessor(accessor_error::Error),
    Infrastructure(String),
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    id: &ProjectId,
    accessor: &Accessor,
) -> Result<Option<Project>, Error> {
    let user = accessor_validator::require_login(accessor).map_err(Error::Accessor)?;
    uow.project_repository()
        .find_by_id(id, user.id())
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::Project;
    use crate::domain::models::user::UserId;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};
    use uuid::Uuid;

    #[tokio::test]
    async fn test_get_project_returns_specified_project_from_multiple() {
        let target_id = ProjectId(Uuid::new_v4());
        let other_id = ProjectId(Uuid::new_v4());
        let target_project = Project::from_raw(
            target_id.clone(),
            test_owner(),
            "対象プロジェクト".to_string(),
        );
        let other_project = Project::from_raw(
            other_id.clone(),
            test_owner(),
            "別のプロジェクト".to_string(),
        );

        let mut uow = MockUnitOfWork::default();
        uow.project_repository().save(&other_project).await.unwrap();
        uow.project_repository()
            .save(&target_project)
            .await
            .unwrap();

        let result = execute(&mut uow, &target_id, &test_accessor()).await;

        assert!(result.is_ok());
        let found = result.unwrap();
        assert!(found.is_some());

        let project = found.unwrap();
        assert_eq!(project.id(), &target_id);
        assert_eq!(project.name(), "対象プロジェクト");
    }

    #[tokio::test]
    async fn test_get_project_not_found() {
        let project = Project::from_raw(
            ProjectId(Uuid::new_v4()),
            test_owner(),
            "既存プロジェクト".to_string(),
        );
        let mut uow = MockUnitOfWork::default();
        uow.project_repository().save(&project).await.unwrap();

        let non_existing_id = ProjectId(Uuid::new_v4());
        let result = execute(&mut uow, &non_existing_id, &test_accessor()).await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_get_project_returns_none_for_project_owned_by_another_user() {
        let id = ProjectId(Uuid::new_v4());
        let project =
            Project::from_raw(id.clone(), UserId::new(), "他人のプロジェクト".to_string());
        let mut uow = MockUnitOfWork::default();
        uow.project_repository().save(&project).await.unwrap();

        let result = execute(&mut uow, &id, &test_accessor()).await;

        assert!(result.unwrap().is_none());
    }
}
