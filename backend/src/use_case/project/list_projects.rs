use crate::domain::errors::accessor_error;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::project::Project;
use crate::domain::validators::accessor::accessor_validator;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::{ProjectSort, UnitOfWork};

#[derive(Debug)]
pub enum Error {
    Accessor(accessor_error::Error),
    Infrastructure(String),
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    accessor: &Accessor,
) -> Result<Vec<Project>, Error> {
    let user = accessor_validator::require_login(accessor).map_err(Error::Accessor)?;
    uow.project_repository()
        .find_all(user.id(), ProjectSort::default())
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::{Project, ProjectId};
    use crate::domain::models::user::UserId;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};
    use uuid::Uuid;

    #[tokio::test]
    async fn test_list_projects_returns_sorted_by_name_asc() {
        let p1 = Project::from_raw(
            ProjectId(Uuid::new_v4()),
            test_owner(),
            "B Project".to_string(),
        );
        let p2 = Project::from_raw(
            ProjectId(Uuid::new_v4()),
            test_owner(),
            "A Project".to_string(),
        );
        let p3 = Project::from_raw(
            ProjectId(Uuid::new_v4()),
            test_owner(),
            "C Project".to_string(),
        );

        let mut uow = MockUnitOfWork::default();
        uow.project_repository().save(&p1).await.unwrap();
        uow.project_repository().save(&p2).await.unwrap();
        uow.project_repository().save(&p3).await.unwrap();

        let result = execute(&mut uow, &test_accessor()).await;

        assert!(result.is_ok());
        let projects = result.unwrap();
        assert_eq!(projects.len(), 3);
        assert_eq!(projects[0].name(), "A Project");
        assert_eq!(projects[1].name(), "B Project");
        assert_eq!(projects[2].name(), "C Project");
    }

    #[tokio::test]
    async fn test_list_projects_empty() {
        let mut uow = MockUnitOfWork::default();
        let result = execute(&mut uow, &test_accessor()).await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_projects_returns_only_projects_owned_by_the_user() {
        let mine = Project::from_raw(ProjectId(Uuid::new_v4()), test_owner(), "自分".to_string());
        let theirs =
            Project::from_raw(ProjectId(Uuid::new_v4()), UserId::new(), "他人".to_string());
        let mut uow = MockUnitOfWork::default();
        uow.project_repository().save(&mine).await.unwrap();
        uow.project_repository().save(&theirs).await.unwrap();

        let projects = execute(&mut uow, &test_accessor()).await.unwrap();

        assert_eq!(projects, vec![mine]);
    }
}
