use async_graphql::{Context, ErrorExtensions, Object, Result, ID};

use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::types::shared_trial::SharedTrial;
use crate::use_case::shared_trial::view_shared_trial;

#[derive(Default)]
pub struct SharedTrialQuery;

#[Object]
impl SharedTrialQuery {
    /// 共有リンクの Trial。未ログインでも呼べる（`public_operations.rs`）
    async fn shared_trial(&self, ctx: &Context<'_>, id: ID) -> Result<SharedTrial> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&id)?;

        let view = view_shared_trial::execute(&mut uow, trial_id, &ctx.reviewer()?)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(SharedTrial(view))
    }
}
