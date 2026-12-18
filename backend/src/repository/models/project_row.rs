//! ProjectRow DBモデル

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::user::UserId;
use crate::ports::project_repository::ProjectSortColumn;
use crate::ports::sort::SortColumn;

#[derive(Debug, FromRow)]
pub struct ProjectRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProjectRow> for Project {
    fn from(row: ProjectRow) -> Self {
        Project::from_raw(ProjectId(row.id), UserId(row.owner_id), row.name)
    }
}

impl SortColumn for ProjectSortColumn {
    fn as_sql_column(&self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::CreatedAt => "created_at",
            Self::UpdatedAt => "updated_at",
        }
    }
}
