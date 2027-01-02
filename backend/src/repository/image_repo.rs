use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::models::image::{Image, ImageId, ImageTarget};
use crate::domain::models::user::UserId;
use crate::infrastructure::object_storage::{ObjectKey, ObjectStorageError, S3ObjectStorage};
use crate::ports::error::RepositoryError;
use crate::ports::image_repository::ImageRepository;

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::ImageRow;

const CONTENT_TYPE: &str = "image/jpeg";
const URL_LIFETIME: Duration = Duration::from_secs(60 * 60);

fn content_key(id: &ImageId) -> ObjectKey {
    ObjectKey::new(format!("images/{}.jpg", id.0))
}

fn map_storage_error(error: ObjectStorageError) -> RepositoryError {
    RepositoryError::Internal {
        message: error.to_string(),
    }
}

#[derive(Clone)]
pub struct PgImageRepository {
    executor: PgExecutor,
    object_storage: Arc<S3ObjectStorage>,
}

impl PgImageRepository {
    pub fn new(executor: PgExecutor, object_storage: Arc<S3ObjectStorage>) -> Self {
        Self {
            executor,
            object_storage,
        }
    }

    /// 対象の行をロックする。`OF` で、結合した trials・projects の行はロックしない。
    /// `FOR NO KEY UPDATE` は同じロックどうしでは待たされ、子の行の外部キー検査（`KEY SHARE`）は待たせない
    async fn lock_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<bool, RepositoryError> {
        let query = match target {
            ImageTarget::Trial(trial_id) => sqlx::query_as::<_, (Uuid,)>(
                r#"
                SELECT trials.id FROM trials
                JOIN projects ON projects.id = trials.project_id
                WHERE trials.id = $1 AND projects.owner_id = $2
                FOR NO KEY UPDATE OF trials
                "#,
            )
            .bind(trial_id.0)
            .bind(owner_id.0),
            ImageTarget::Step(trial_id, step_id) => sqlx::query_as::<_, (Uuid,)>(
                r#"
                SELECT steps.id FROM steps
                JOIN trials ON trials.id = steps.trial_id
                JOIN projects ON projects.id = trials.project_id
                WHERE steps.id = $1 AND steps.trial_id = $2 AND projects.owner_id = $3
                FOR NO KEY UPDATE OF steps
                "#,
            )
            .bind(step_id.0)
            .bind(trial_id.0)
            .bind(owner_id.0),
        };

        self.executor
            .fetch_optional(query)
            .await
            .map(|row| row.is_some())
            .map_err(|e| map_sqlx_error(e, "image"))
    }
}

#[async_trait]
impl ImageRepository for PgImageRepository {
    async fn count_locking_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Option<usize>, RepositoryError> {
        if !self.lock_target(target, owner_id).await? {
            return Ok(None);
        }

        // ロックと別の文で数える。PostgreSQL の READ COMMITTED は文ごとにスナップショットを取るので、
        // ロックを待った間に commit された行も数えられる
        let count: i64 = self
            .executor
            .fetch_one_scalar(
                sqlx::query_scalar(
                    "SELECT COUNT(*) FROM images WHERE trial_id = $1 AND step_id IS NOT DISTINCT FROM $2",
                )
                .bind(target.trial_id().0)
                .bind(target.step_id().map(|id| id.0)),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "image"))?;

        usize::try_from(count)
            .map(Some)
            .map_err(|e| RepositoryError::Internal {
                message: e.to_string(),
            })
    }

    async fn insert(&self, image: &Image) -> Result<(), RepositoryError> {
        self.executor
            .execute(
                sqlx::query("INSERT INTO images (id, trial_id, step_id) VALUES ($1, $2, $3)")
                    .bind(image.id().0)
                    .bind(image.target().trial_id().0)
                    .bind(image.target().step_id().map(|id| id.0)),
            )
            .await
            .map_err(|e| map_sqlx_error(e, "image"))?;
        Ok(())
    }

    async fn find_by_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Vec<Image>, RepositoryError> {
        let query = sqlx::query_as::<_, ImageRow>(
            r#"
            SELECT images.id, images.trial_id, images.step_id FROM images
            JOIN trials ON trials.id = images.trial_id
            JOIN projects ON projects.id = trials.project_id
            WHERE images.trial_id = $1 AND images.step_id IS NOT DISTINCT FROM $2
              AND projects.owner_id = $3
            ORDER BY images.seq
            "#,
        )
        .bind(target.trial_id().0)
        .bind(target.step_id().map(|id| id.0))
        .bind(owner_id.0);

        let rows = self
            .executor
            .fetch_all(query)
            .await
            .map_err(|e| map_sqlx_error(e, "image"))?;
        Ok(rows.into_iter().map(Image::from).collect())
    }

    async fn find_by_id(
        &self,
        id: &ImageId,
        owner_id: &UserId,
    ) -> Result<Option<Image>, RepositoryError> {
        let query = sqlx::query_as::<_, ImageRow>(
            r#"
            SELECT images.id, images.trial_id, images.step_id FROM images
            JOIN trials ON trials.id = images.trial_id
            JOIN projects ON projects.id = trials.project_id
            WHERE images.id = $1 AND projects.owner_id = $2
            "#,
        )
        .bind(id.0)
        .bind(owner_id.0);

        let row = self
            .executor
            .fetch_optional(query)
            .await
            .map_err(|e| map_sqlx_error(e, "image"))?;
        Ok(row.map(Image::from))
    }

    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError> {
        let result = self
            .executor
            .execute(sqlx::query("DELETE FROM images WHERE id = $1").bind(id.0))
            .await
            .map_err(|e| map_sqlx_error(e, "image"))?;
        if result.rows_affected() == 0 {
            return Err(RepositoryError::NotFound {
                entity: "image".to_string(),
                id: id.0.to_string(),
            });
        }
        Ok(())
    }

    async fn put_content(&self, id: &ImageId, bytes: Vec<u8>) -> Result<(), RepositoryError> {
        self.object_storage
            .put(&content_key(id), bytes, CONTENT_TYPE)
            .await
            .map_err(map_storage_error)
    }

    async fn content_url(&self, id: &ImageId) -> Result<String, RepositoryError> {
        self.object_storage
            .presigned_get_url(&content_key(id), URL_LIFETIME)
            .await
            .map_err(map_storage_error)
    }

    async fn delete_content(&self, id: &ImageId) -> Result<(), RepositoryError> {
        self.object_storage
            .delete(&content_key(id))
            .await
            .map_err(map_storage_error)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::domain::models::step::StepId;
    use crate::domain::models::trial::TrialId;
    use crate::ports::UnitOfWork;
    use crate::repository::test_support::{
        insert_project_owned_by, test_owner, unreachable_object_storage,
    };
    use crate::repository::PgUnitOfWork;

    async fn insert_trial(pool: &PgPool) -> TrialId {
        let project_id = Uuid::new_v4();
        insert_project_owned_by(pool, project_id, &test_owner()).await;
        let trial_id = TrialId::new();
        sqlx::query("INSERT INTO trials (id, project_id) VALUES ($1, $2)")
            .bind(trial_id.0)
            .bind(project_id)
            .execute(pool)
            .await
            .unwrap();
        trial_id
    }

    async fn insert_step(pool: &PgPool, trial_id: &TrialId) -> StepId {
        let step_id = StepId::new();
        sqlx::query(
            "INSERT INTO steps (id, trial_id, name, position) VALUES ($1, $2, 'こね', \
             (SELECT COUNT(*) FROM steps WHERE trial_id = $2))",
        )
        .bind(step_id.0)
        .bind(trial_id.0)
        .execute(pool)
        .await
        .unwrap();
        step_id
    }

    fn repo(pool: &PgPool) -> PgImageRepository {
        PgImageRepository::new(
            PgExecutor::from_pool(pool.clone()),
            unreachable_object_storage(),
        )
    }

    async fn add(repo: &PgImageRepository, target: &ImageTarget) -> Image {
        let image = Image::new(target.clone());
        repo.insert(&image).await.unwrap();
        image
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_find_by_target_keeps_trial_and_step_images_apart_in_insertion_order(
        pool: PgPool,
    ) {
        let trial_id = insert_trial(&pool).await;
        let step_id = insert_step(&pool, &trial_id).await;
        let trial = ImageTarget::Trial(trial_id.clone());
        let step = ImageTarget::Step(trial_id, step_id);
        let repo = repo(&pool);

        let mut trial_images = Vec::new();
        let mut step_images = Vec::new();
        for _ in 0..3 {
            trial_images.push(add(&repo, &trial).await);
            step_images.push(add(&repo, &step).await);
        }

        let owner = test_owner();
        assert_eq!(
            repo.find_by_target(&trial, &owner).await.unwrap(),
            trial_images
        );
        assert_eq!(
            repo.find_by_target(&step, &owner).await.unwrap(),
            step_images
        );
        assert_eq!(
            repo.count_locking_target(&trial, &owner).await.unwrap(),
            Some(3)
        );
        assert_eq!(
            repo.count_locking_target(&step, &owner).await.unwrap(),
            Some(3)
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_other_users_see_nothing(pool: PgPool) {
        let trial_id = insert_trial(&pool).await;
        let step_id = insert_step(&pool, &trial_id).await;
        let repo = repo(&pool);
        let other = UserId::new();

        for target in [
            ImageTarget::Trial(trial_id.clone()),
            ImageTarget::Step(trial_id, step_id),
        ] {
            let image = add(&repo, &target).await;

            assert_eq!(
                repo.count_locking_target(&target, &other).await.unwrap(),
                None
            );
            assert_eq!(repo.find_by_target(&target, &other).await.unwrap(), vec![]);
            assert_eq!(repo.find_by_id(image.id(), &other).await.unwrap(), None);
            assert_eq!(
                repo.find_by_id(image.id(), &test_owner()).await.unwrap(),
                Some(image)
            );
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_step_target_requires_the_step_to_belong_to_the_trial(pool: PgPool) {
        let trial_id = insert_trial(&pool).await;
        let other_trial_id = insert_trial(&pool).await;
        let step_id = insert_step(&pool, &other_trial_id).await;

        let count = repo(&pool)
            .count_locking_target(&ImageTarget::Step(trial_id, step_id), &test_owner())
            .await
            .unwrap();

        assert_eq!(count, None);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_delete_returns_not_found_when_already_deleted(pool: PgPool) {
        let trial_id = insert_trial(&pool).await;
        let repo = repo(&pool);
        let image = add(&repo, &ImageTarget::Trial(trial_id)).await;

        repo.delete(image.id()).await.unwrap();

        assert!(matches!(
            repo.delete(image.id()).await,
            Err(RepositoryError::NotFound { .. })
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_locking_a_trial_does_not_block_adding_its_steps(pool: PgPool) {
        let trial_id = insert_trial(&pool).await;
        let mut uow = PgUnitOfWork::new(pool.clone(), unreachable_object_storage());
        uow.begin().await.unwrap();
        uow.image_repository()
            .count_locking_target(&ImageTarget::Trial(trial_id.clone()), &test_owner())
            .await
            .unwrap();

        tokio::time::timeout(Duration::from_secs(5), insert_step(&pool, &trial_id))
            .await
            .expect("工程の追加がロックに待たされた");

        uow.rollback().await.unwrap();
    }

    #[tokio::test]
    async fn test_content_url_points_to_the_jpeg_of_the_image_and_lasts_an_hour() {
        let pool = PgPool::connect_lazy("postgres://localhost/unused").unwrap();
        let id = ImageId::new();

        let url = repo(&pool).content_url(&id).await.unwrap();

        let expected = format!("http://localhost:9000/bucket/images/{}.jpg?", id.0);
        assert!(url.starts_with(&expected), "{url}");
        assert!(url.contains("X-Amz-Expires=3600"), "{url}");
    }
}
