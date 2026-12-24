use async_graphql::{Context, Result};
use sqlx::PgPool;

use crate::domain::models::user::User;
use crate::repository::{PgUnitOfWork, S3ObjectStorage};

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    fn object_storage(&self) -> Result<&S3ObjectStorage>;

    /// 認証を通ったリクエストにだけ入っている
    fn current_user(&self) -> Result<&User>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn object_storage(&self) -> Result<&S3ObjectStorage> {
        self.data::<S3ObjectStorage>()
    }

    fn current_user(&self) -> Result<&User> {
        self.data::<User>()
    }
}
