use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::sort::Sort;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectSortColumn {
    #[default]
    Name,
    CreatedAt,
    UpdatedAt,
}

pub type ProjectSort = Sort<ProjectSortColumn>;

#[async_trait::async_trait]
pub trait ProjectRepository: Send + Sync {
    async fn find_by_id(
        &self,
        id: &ProjectId,
        owner_id: &UserId,
    ) -> Result<Option<Project>, RepositoryError>;

    async fn find_all(
        &self,
        owner_id: &UserId,
        sort: ProjectSort,
    ) -> Result<Vec<Project>, RepositoryError>;

    async fn exists_by_name(&self, owner_id: &UserId, name: &str) -> Result<bool, RepositoryError>;

    async fn save(&self, project: &Project) -> Result<(), RepositoryError>;
}
