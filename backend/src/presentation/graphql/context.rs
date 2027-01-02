use async_graphql::{Context, Result};

use crate::domain::models::user::User;
use crate::global;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    /// 認証を通ったリクエストにだけ入っている
    fn current_user(&self) -> Result<&User>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        Ok(PgUnitOfWork::new(global::pool(), global::object_storage()))
    }

    fn current_user(&self) -> Result<&User> {
        self.data::<User>()
    }
}
