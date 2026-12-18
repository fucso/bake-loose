//! ProjectRepository トレイト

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
    /// `owner_id` のユーザーが所有する Project だけを対象にする。他のユーザーの Project は存在しない場合と同じく `None` を返す。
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

    /// 名前の重複は所有者ごとに判定する。
    async fn exists_by_name(&self, owner_id: &UserId, name: &str) -> Result<bool, RepositoryError>;

    /// プロジェクトを保存（新規作成または更新）する
    async fn save(&self, project: &Project) -> Result<(), RepositoryError>;
}
