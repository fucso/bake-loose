use async_graphql::{Context, ErrorExtensions, Result};
use sqlx::PgPool;

use crate::domain::models::trial_review::{BrowserId, Reviewer};
use crate::domain::models::user::User;
use crate::presentation::graphql::error::GraphQLError;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    /// ログイン必須の操作が使う。未ログインのリクエストでは UNAUTHENTICATED のエラーにする
    fn current_user(&self) -> Result<&User>;

    /// 共有リンク用の操作が使う。ログイン中か未ログインかを区別し、ブラウザの識別子を必須にする
    fn reviewer(&self) -> Result<Reviewer>;

    fn browser_id(&self) -> Result<BrowserId>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        let pool = self.data::<PgPool>()?;
        Ok(PgUnitOfWork::new(pool.clone()))
    }

    fn current_user(&self) -> Result<&User> {
        self.data_opt::<User>()
            .ok_or_else(|| GraphQLError::new("ログインが必要です", "UNAUTHENTICATED").extend())
    }

    fn reviewer(&self) -> Result<Reviewer> {
        let browser_id = self.browser_id()?;
        Ok(match self.data_opt::<User>() {
            Some(user) => Reviewer::LoggedIn {
                user_id: user.id().clone(),
                browser_id,
            },
            None => Reviewer::Guest { browser_id },
        })
    }

    fn browser_id(&self) -> Result<BrowserId> {
        self.data_opt::<BrowserId>().copied().ok_or_else(|| {
            GraphQLError::new("ブラウザの識別子（UUID）が必要です", "VALIDATION_ERROR").extend()
        })
    }
}
