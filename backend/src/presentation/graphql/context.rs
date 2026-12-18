//! GraphQL Context 拡張
//!
//! Context にヘルパー関数を追加する。

use async_graphql::{Context, Result};
use sqlx::PgPool;

use crate::domain::models::user::User;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    /// リクエストを送ったユーザー。認証を通ったリクエストにだけ入っている。
    fn current_user(&self) -> Result<&User>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn current_user(&self) -> Result<&User> {
        self.data::<User>()
    }
}
