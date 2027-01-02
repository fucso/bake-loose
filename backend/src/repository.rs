pub mod error;
pub mod executor;
pub mod image_repo;
pub mod models;
pub mod naming_conventions;
pub mod pg_unit_of_work;
pub mod project_repo;
pub mod trial_repo;
pub mod user_repo;

pub use pg_unit_of_work::PgUnitOfWork;

#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::Arc;

    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::domain::models::user::UserId;
    use crate::infrastructure::object_storage::{ObjectStorageConfig, S3ObjectStorage};

    pub fn test_owner() -> UserId {
        UserId(Uuid::from_u128(1))
    }

    /// 通信しないテスト用。URL の署名は通信なしでできる
    pub fn unreachable_object_storage() -> Arc<S3ObjectStorage> {
        let config = ObjectStorageConfig {
            endpoint: "http://rustfs.invalid:9000".to_string(),
            public_endpoint: "http://localhost:9000".to_string(),
            bucket: "bucket".to_string(),
            region: "us-east-1".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
        };
        Arc::new(S3ObjectStorage::connect(&config).unwrap())
    }

    /// Project の外部キー制約を満たすため
    pub async fn insert_user(pool: &PgPool, id: &UserId) {
        sqlx::query(
            "INSERT INTO users (id, firebase_uid) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING",
        )
        .bind(id.0)
        .bind(format!("test-firebase-uid-{}", id.0))
        .execute(pool)
        .await
        .expect("Failed to insert test user");
    }

    /// name の一意制約に当たらないよう、name に id を含める
    pub async fn insert_project_owned_by(pool: &PgPool, id: Uuid, owner_id: &UserId) {
        insert_user(pool, owner_id).await;
        sqlx::query("INSERT INTO projects (id, owner_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(owner_id.0)
            .bind(format!("テスト用プロジェクト-{id}"))
            .execute(pool)
            .await
            .expect("Failed to insert test project");
    }
}
