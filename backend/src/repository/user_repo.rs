use async_trait::async_trait;

use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::user_repository::UserRepository;

use super::error::map_sqlx_error;
use super::executor::PgExecutor;
use super::models::UserRow;

#[derive(Clone)]
pub struct PgUserRepository {
    executor: PgExecutor,
}

impl PgUserRepository {
    pub fn new(executor: PgExecutor) -> Self {
        Self { executor }
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn find_by_firebase_uid(
        &self,
        firebase_uid: &str,
    ) -> Result<Option<UserId>, RepositoryError> {
        let query = sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE firebase_uid = $1")
            .bind(firebase_uid);

        self.executor
            .fetch_optional(query)
            .await
            .map(|row| row.map(UserId::from))
            .map_err(|e| map_sqlx_error(e, "user"))
    }

    async fn save_if_absent(
        &self,
        user_id: &UserId,
        firebase_uid: &str,
    ) -> Result<(), RepositoryError> {
        let query = sqlx::query(
            r#"
            INSERT INTO users (id, firebase_uid)
            VALUES ($1, $2)
            ON CONFLICT (firebase_uid) DO NOTHING
            "#,
        )
        .bind(user_id.0)
        .bind(firebase_uid);

        self.executor
            .execute(query)
            .await
            .map(|_| ())
            .map_err(|e| map_sqlx_error(e, "user"))
    }
}
