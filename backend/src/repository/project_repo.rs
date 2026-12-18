//! PgProjectRepository 実装

use async_trait::async_trait;

use crate::domain::models::project::{Project, ProjectId};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::project_repository::{ProjectRepository, ProjectSort};

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::ProjectRow;

/// PostgreSQL 用の ProjectRepository 実装
///
/// `PgExecutor` を使用して、pool 直接または
/// トランザクション内のどちらでも動作する。
#[derive(Clone)]
pub struct PgProjectRepository {
    executor: PgExecutor,
}

impl PgProjectRepository {
    pub fn new(executor: PgExecutor) -> Self {
        Self { executor }
    }
}

#[async_trait]
impl ProjectRepository for PgProjectRepository {
    async fn find_by_id(
        &self,
        id: &ProjectId,
        owner_id: &UserId,
    ) -> Result<Option<Project>, RepositoryError> {
        let query = sqlx::query_as::<_, ProjectRow>(
            "SELECT * FROM projects WHERE id = $1 AND owner_id = $2",
        )
        .bind(id.0)
        .bind(owner_id.0);

        self.executor
            .fetch_optional(query)
            .await
            .map(|row| row.map(Project::from))
            .map_err(|e| map_sqlx_error(e, "project"))
    }

    async fn find_all(
        &self,
        owner_id: &UserId,
        sort: ProjectSort,
    ) -> Result<Vec<Project>, RepositoryError> {
        // カラム名は enum から取得するので SQL インジェクションの心配なし
        let sql = format!(
            "SELECT * FROM projects WHERE owner_id = $1 {}",
            sort.to_order_by_clause()
        );
        let query = sqlx::query_as::<_, ProjectRow>(&sql).bind(owner_id.0);

        self.executor
            .fetch_all(query)
            .await
            .map(|rows| rows.into_iter().map(Project::from).collect())
            .map_err(|e| map_sqlx_error(e, "project"))
    }

    async fn exists_by_name(&self, owner_id: &UserId, name: &str) -> Result<bool, RepositoryError> {
        let query = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE owner_id = $1 AND name = $2)",
        )
        .bind(owner_id.0)
        .bind(name);

        self.executor
            .fetch_one_scalar(query)
            .await
            .map_err(|e| map_sqlx_error(e, "project"))
    }

    async fn save(&self, project: &Project) -> Result<(), RepositoryError> {
        let query = sqlx::query(
            r#"
            INSERT INTO projects (id, owner_id, name, created_at, updated_at)
            VALUES ($1, $2, $3, NOW(), NOW())
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                updated_at = NOW()
            "#,
        )
        .bind(project.id().0)
        .bind(project.owner_id().0)
        .bind(project.name());

        self.executor
            .execute(query)
            .await
            .map(|_| ())
            .map_err(|e| map_sqlx_error(e, "project"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{ProjectSortColumn, SortDirection};
    use crate::repository::test_support::{insert_user, test_owner};
    use sqlx::PgPool;
    use uuid::Uuid;

    async fn insert_test_project(pool: &PgPool, id: Uuid, name: &str) {
        insert_project_for(pool, id, &test_owner(), name).await;
    }

    async fn insert_project_for(pool: &PgPool, id: Uuid, owner_id: &UserId, name: &str) {
        insert_user(pool, owner_id).await;
        sqlx::query(
            r#"
            INSERT INTO projects (id, owner_id, name, created_at, updated_at)
            VALUES ($1, $2, $3, NOW(), NOW())
            "#,
        )
        .bind(id)
        .bind(owner_id.0)
        .bind(name)
        .execute(pool)
        .await
        .expect("Failed to insert test project");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_returns_project_when_exists(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        let test_id = Uuid::new_v4();
        let test_name = "テスト用ピザ生地";
        insert_test_project(&pool, test_id, test_name).await;

        let result = repo.find_by_id(&ProjectId(test_id), &test_owner()).await;

        assert!(result.is_ok());
        let project = result.unwrap();
        assert!(project.is_some());
        let project = project.unwrap();
        assert_eq!(project.id().0, test_id);
        assert_eq!(project.name(), test_name);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_returns_none_when_not_exists(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool));

        let non_existent_id = Uuid::new_v4();
        let result = repo
            .find_by_id(&ProjectId(non_existent_id), &test_owner())
            .await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_with_name_asc(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        let test_id1 = Uuid::new_v4();
        let test_id2 = Uuid::new_v4();
        let test_id3 = Uuid::new_v4();
        insert_test_project(&pool, test_id1, "チーズケーキ").await;
        insert_test_project(&pool, test_id2, "アップルパイ").await;
        insert_test_project(&pool, test_id3, "バゲット").await;

        let sort = ProjectSort::new(ProjectSortColumn::Name, SortDirection::Asc);
        let result = repo.find_all(&test_owner(), sort).await;

        assert!(result.is_ok());
        let projects = result.unwrap();
        assert_eq!(projects.len(), 3);

        assert_eq!(projects[0].name(), "アップルパイ");
        assert_eq!(projects[1].name(), "チーズケーキ");
        assert_eq!(projects[2].name(), "バゲット");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_with_created_at_desc(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        let test_id1 = Uuid::new_v4();
        let test_id2 = Uuid::new_v4();
        insert_test_project(&pool, test_id1, "プロジェクト1").await;
        // 少し待って2件目を投入（created_atの差を作る）
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        insert_test_project(&pool, test_id2, "プロジェクト2").await;

        let sort = ProjectSort::new(ProjectSortColumn::CreatedAt, SortDirection::Desc);
        let result = repo.find_all(&test_owner(), sort).await;

        assert!(result.is_ok());
        let projects = result.unwrap();
        assert_eq!(projects.len(), 2);

        assert_eq!(projects[0].id().0, test_id2);
        assert_eq!(projects[1].id().0, test_id1);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_inserts_new_project(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        insert_user(&pool, &test_owner()).await;
        let new_project = Project::new(test_owner(), "新規プロジェクト".to_string());

        let result = repo.save(&new_project).await;
        assert!(result.is_ok());

        let found = repo
            .find_by_id(new_project.id(), &test_owner())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.name(), "新規プロジェクト");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_save_updates_existing_project(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        let existing_id = Uuid::new_v4();
        insert_test_project(&pool, existing_id, "更新前プロジェクト").await;
        let project_to_update = repo
            .find_by_id(&ProjectId(existing_id), &test_owner())
            .await
            .unwrap()
            .unwrap();

        let updated_project = Project::from_raw(
            project_to_update.id().clone(),
            test_owner(),
            "更新後プロジェクト".to_string(),
        );
        let result = repo.save(&updated_project).await;
        assert!(result.is_ok());

        let found = repo
            .find_by_id(&ProjectId(existing_id), &test_owner())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.name(), "更新後プロジェクト");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_exists_by_name_returns_true_when_exists(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));

        insert_test_project(&pool, Uuid::new_v4(), "存在するプロジェクト").await;

        let result = repo
            .exists_by_name(&test_owner(), "存在するプロジェクト")
            .await;
        assert!(result.is_ok());
        assert!(result.unwrap());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_exists_by_name_returns_false_when_not_exists(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool));
        let result = repo
            .exists_by_name(&test_owner(), "存在しないプロジェクト")
            .await;
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_id_hides_project_owned_by_another_user(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));
        let id = Uuid::new_v4();
        let other_owner = UserId::new();
        insert_project_for(&pool, id, &other_owner, "他人のプロジェクト").await;

        let found = repo
            .find_by_id(&ProjectId(id), &test_owner())
            .await
            .unwrap();
        let found_by_owner = repo.find_by_id(&ProjectId(id), &other_owner).await.unwrap();

        assert!(found.is_none());
        assert!(found_by_owner.is_some());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_all_returns_only_projects_of_the_owner(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));
        insert_test_project(&pool, Uuid::new_v4(), "自分のプロジェクト").await;
        insert_project_for(&pool, Uuid::new_v4(), &UserId::new(), "他人のプロジェクト").await;

        let projects = repo
            .find_all(&test_owner(), ProjectSort::default())
            .await
            .unwrap();

        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name(), "自分のプロジェクト");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_name_uniqueness_is_per_owner(pool: PgPool) {
        let repo = PgProjectRepository::new(PgExecutor::from_pool(pool.clone()));
        let other_owner = UserId::new();
        insert_user(&pool, &other_owner).await;
        insert_test_project(&pool, Uuid::new_v4(), "同じ名前").await;

        assert!(repo
            .exists_by_name(&test_owner(), "同じ名前")
            .await
            .unwrap());
        assert!(!repo.exists_by_name(&other_owner, "同じ名前").await.unwrap());

        repo.save(&Project::new(other_owner, "同じ名前".to_string()))
            .await
            .expect("別のユーザーなら同じ名前を保存できる");
        let duplicate = repo
            .save(&Project::new(test_owner(), "同じ名前".to_string()))
            .await;
        assert_eq!(
            duplicate,
            Err(RepositoryError::Conflict {
                entity: "project".to_string(),
                field: "owner_id_name".to_string(),
            })
        );
    }
}
