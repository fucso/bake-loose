use async_graphql::{Context, ErrorExtensions, Object, Result, ID};

use crate::domain::errors::trial_review_error;
use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::types::shared_trial::SharedTrial;
use crate::use_case::shared_trial::rate_shared_trial;

#[derive(Default)]
pub struct SharedTrialMutation;

#[Object]
impl SharedTrialMutation {
    /// 共有リンクの Trial に星をつける。未ログインでも呼べる（`public_operations.rs`）
    async fn rate_shared_trial(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        rating: i32,
    ) -> Result<SharedTrial> {
        let mut uow = ctx.create_unit_of_work()?;
        let rating = u8::try_from(rating).map_err(|_| {
            trial_review_error::Error::RatingOutOfRange
                .to_user_facing()
                .extend()
        })?;

        let input = rate_shared_trial::Input {
            trial_id: parse_uuid(&trial_id)?,
            reviewer: ctx.reviewer()?,
            rating,
        };

        let view = rate_shared_trial::execute(&mut uow, input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(SharedTrial(view))
    }
}
