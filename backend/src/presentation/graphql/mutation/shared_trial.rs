use async_graphql::{Context, ErrorExtensions, Object, Result, ID};

use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::types::shared_trial::SharedTrial;
use crate::use_case::shared_trial::rate_shared_trial;

#[derive(Default)]
pub struct SharedTrialMutation;

#[Object]
impl SharedTrialMutation {
    /// 完了した Trial に星をつける。未ログインでも呼べる
    async fn rate_shared_trial(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        rating: i32,
    ) -> Result<SharedTrial> {
        let mut uow = ctx.create_unit_of_work()?;

        let input = rate_shared_trial::Input {
            trial_id: parse_uuid(&trial_id)?,
            accessor: ctx.accessor()?.clone(),
            rating,
        };

        let view = rate_shared_trial::execute(&mut uow, input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(SharedTrial(view))
    }
}
