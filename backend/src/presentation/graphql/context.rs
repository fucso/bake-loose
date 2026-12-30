use async_graphql::{Context, Result};
use sqlx::PgPool;

use crate::domain::models::user::User;
use crate::repository::{PgUnitOfWork, S3ImageStorage};

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    fn image_storage(&self) -> Result<&S3ImageStorage>;

    /// 認証を通ったリクエストにだけ入っている
    fn current_user(&self) -> Result<&User>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn image_storage(&self) -> Result<&S3ImageStorage> {
        self.data::<S3ImageStorage>()
    }

    fn current_user(&self) -> Result<&User> {
        self.data::<User>()
    }
}
