use async_graphql::{Context, ErrorExtensions, Object, Result, ID};

use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::scope::trial::{
    review_summary_request_from_look_ahead, trial_scope_from_look_ahead,
};
use crate::presentation::graphql::types::trial::Trial;
use crate::use_case::trial::{get_trial, list_trials_by_project};

#[derive(Default)]
pub struct TrialQuery;

#[Object]
impl TrialQuery {
    async fn trial(&self, ctx: &Context<'_>, id: ID) -> Result<Option<Trial>> {
        let mut uow = ctx.create_unit_of_work()?;

        let trial_id = parse_uuid(&id)?;
        let scope = trial_scope_from_look_ahead(ctx.look_ahead());
        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let result = get_trial::execute(&mut uow, trial_id, ctx.current_user()?, scope, summary)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(result.map(Trial::from))
    }

    async fn trials_by_project(&self, ctx: &Context<'_>, project_id: ID) -> Result<Vec<Trial>> {
        let mut uow = ctx.create_unit_of_work()?;

        let project_id = parse_uuid(&project_id)?;
        let scope = trial_scope_from_look_ahead(ctx.look_ahead());
        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let result = list_trials_by_project::execute(
            &mut uow,
            project_id,
            ctx.current_user()?,
            scope,
            summary,
        )
        .await
        .map_err(|e| e.to_user_facing().extend())?;

        Ok(result.into_iter().map(Trial::from).collect())
    }
}
