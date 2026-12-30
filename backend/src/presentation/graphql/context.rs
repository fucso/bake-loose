use async_graphql::{Context, Result};
use sqlx::PgPool;

use crate::domain::models::user::User;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    /// 呼び出し元。リクエストには必ず付いている。ログインの検証は use_case が行う
    fn user(&self) -> Result<&User>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn user(&self) -> Result<&User> {
        self.data::<User>()
    }
}
