use async_graphql::{Context, ErrorExtensions, Result};
use sqlx::PgPool;

use crate::domain::models::trial_review::BrowserId;
use crate::domain::models::user::User;
use crate::presentation::graphql::error::GraphQLError;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    /// 認証を通ったリクエストにだけ入っている
    fn current_user(&self) -> Result<&User>;

    /// リクエストヘッダーの識別子が UUID として読めたときだけ入っている
    fn browser_id(&self) -> Result<BrowserId>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn current_user(&self) -> Result<&User> {
        self.data::<User>()
    }

    fn browser_id(&self) -> Result<BrowserId> {
        self.data_opt::<BrowserId>().copied().ok_or_else(|| {
            GraphQLError::new("ブラウザの識別子（UUID）が必要です", "VALIDATION_ERROR").extend()
        })
    }
}
