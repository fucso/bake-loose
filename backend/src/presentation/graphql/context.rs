use async_graphql::{Context, ErrorExtensions, Result};
use sqlx::PgPool;

use crate::domain::models::trial_review::{BrowserId, Reviewer};
use crate::domain::models::user::User;
use crate::presentation::graphql::error::GraphQLError;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    fn current_user(&self) -> Result<&User>;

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
