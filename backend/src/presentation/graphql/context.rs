use async_graphql::{Context, Result};

use crate::domain::models::accessor::Accessor;
use crate::repository::PgUnitOfWork;

pub trait ContextExt {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork>;

    fn accessor(&self) -> Result<&Accessor>;
}

impl ContextExt for Context<'_> {
    fn create_unit_of_work(&self) -> Result<PgUnitOfWork> {
        Ok(PgUnitOfWork::new(crate::global::pool()))
    }

    fn accessor(&self) -> Result<&Accessor> {
        self.data::<Accessor>()
    }
}
