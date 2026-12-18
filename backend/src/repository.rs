//! Repository層
//!
//! ports層で定義されたトレイトのPostgreSQL実装を提供する。

pub mod error;
pub mod executor;
pub mod models;
pub mod naming_conventions;
pub mod pg_unit_of_work;
pub mod project_repo;
pub mod trial_repo;
pub mod user_repo;

pub use pg_unit_of_work::PgUnitOfWork;

#[cfg(test)]
pub(crate) mod test_support {
    use sqlx::PgPool;
    use uuid::Uuid;

    use crate::domain::models::user::UserId;

    /// リポジトリのテストで使う、固定のログイン中ユーザー
    pub fn test_owner() -> UserId {
        UserId(Uuid::from_u128(1))
    }

    /// `users` に行を投入する（Project の外部キー制約を満たすため）。同じ `id` なら何もしない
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

    /// `owner_id` が所有する Project 行を投入する。name は一意制約があるため id を含めて衝突を避ける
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
