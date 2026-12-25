use async_graphql::{Context, ErrorExtensions, Json, MaybeUndefined, Object, Result, ID};
use chrono::{DateTime, FixedOffset};
use uuid::Uuid;

use crate::domain::errors::trial_review_error;
// ParameterContent は Json スカラーの入出力形状そのものなので分解せずそのまま使う。
use crate::domain::models::parameter::{Parameter as DomainParameter, ParameterContent};
use crate::domain::models::step::Step as DomainStep;
use crate::domain::models::trial::Trial as DomainTrial;
use crate::presentation::graphql::common::parse_uuid;
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::error::common::missing_after_use_case;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::scope::trial::{
    review_summary_request_from_look_ahead, step_scope_from_look_ahead, trial_scope_from_look_ahead,
};
use crate::presentation::graphql::types::trial::{
    AddStepInput, CreateTrialInput, Parameter, Step, Trial, UpdateStepInput, UpdateTrialInput,
};
use crate::use_case::trial::{
    add_parameter, add_step, complete_step, complete_trial, create_trial, remove_parameter,
    update_parameter, update_step, update_trial,
};
use crate::use_case::trial_review::rate_trial;

fn to_double_option<T>(value: MaybeUndefined<T>) -> Option<Option<T>> {
    match value {
        MaybeUndefined::Undefined => None,
        MaybeUndefined::Null => Some(None),
        MaybeUndefined::Value(v) => Some(Some(v)),
    }
}

fn last_step(trial: &DomainTrial) -> Result<DomainStep> {
    trial.steps().last().cloned().ok_or_else(|| {
        missing_after_use_case("step must be appended after add_step but trial has no steps")
    })
}

fn find_step(trial: &DomainTrial, step_id: Uuid) -> Result<DomainStep> {
    trial
        .steps()
        .iter()
        .find(|s| s.id().0 == step_id)
        .cloned()
        .ok_or_else(|| missing_after_use_case(&format!("step {step_id} not found after use case")))
}

fn find_parameter(
    trial: &DomainTrial,
    step_id: Uuid,
    parameter_id: Uuid,
) -> Result<DomainParameter> {
    let step = find_step(trial, step_id)?;

    step.parameters()
        .iter()
        .find(|p| p.id().0 == parameter_id)
        .cloned()
        .ok_or_else(|| {
            missing_after_use_case(&format!(
                "parameter {parameter_id} not found in step {step_id} after use case"
            ))
        })
}

#[derive(Default)]
pub struct TrialMutation;

#[Object]
impl TrialMutation {
    async fn create_trial(&self, ctx: &Context<'_>, input: CreateTrialInput) -> Result<Trial> {
        let mut uow = ctx.create_unit_of_work()?;
        let project_id = parse_uuid(&input.project_id)?;

        let use_case_input = create_trial::Input {
            user: ctx.current_user()?.clone(),
            project_id,
            name: input.name,
            memo: input.memo,
        };

        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let trial = create_trial::execute(&mut uow, use_case_input, summary)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(trial.into())
    }

    async fn update_trial(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: UpdateTrialInput,
    ) -> Result<Trial> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&id)?;

        let use_case_input = update_trial::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            name: to_double_option(input.name),
            memo: to_double_option(input.memo),
        };

        // 戻り値として選択されたレイヤーを scope に含めないと、DB に Step/Parameter が
        // あってもレスポンスが空配列になる
        let return_scope = trial_scope_from_look_ahead(ctx.look_ahead());

        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let trial = update_trial::execute(&mut uow, use_case_input, return_scope, summary)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(trial.into())
    }

    async fn complete_trial(
        &self,
        ctx: &Context<'_>,
        id: ID,
        completed_at: Option<DateTime<FixedOffset>>,
    ) -> Result<Trial> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&id)?;

        let use_case_input = complete_trial::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            completed_at,
        };

        let return_scope = trial_scope_from_look_ahead(ctx.look_ahead());

        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let trial = complete_trial::execute(&mut uow, use_case_input, return_scope, summary)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(trial.into())
    }

    async fn rate_trial(&self, ctx: &Context<'_>, trial_id: ID, rating: i32) -> Result<Trial> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let rating = u8::try_from(rating).map_err(|_| {
            trial_review_error::Error::RatingOutOfRange
                .to_user_facing()
                .extend()
        })?;

        let use_case_input = rate_trial::Input {
            owner_id: ctx.current_user()?.id().clone(),
            trial_id,
            browser_id: ctx.browser_id()?,
            rating,
        };

        let return_scope = trial_scope_from_look_ahead(ctx.look_ahead());

        let summary = review_summary_request_from_look_ahead(ctx.look_ahead());

        let trial = rate_trial::execute(&mut uow, use_case_input, return_scope, summary)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(trial.into())
    }

    async fn add_step(&self, ctx: &Context<'_>, trial_id: ID, input: AddStepInput) -> Result<Step> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;

        let use_case_input = add_step::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            name: input.name,
            started_at: input.started_at,
        };

        let trial = add_step::execute(&mut uow, use_case_input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(last_step(&trial)?.into())
    }

    async fn update_step(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        input: UpdateStepInput,
    ) -> Result<Step> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let step_id = parse_uuid(&step_id)?;

        let use_case_input = update_step::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            step_id,
            name: input.name,
            started_at: to_double_option(input.started_at),
        };

        let return_scope = step_scope_from_look_ahead(ctx.look_ahead());

        let trial = update_step::execute(&mut uow, use_case_input, return_scope)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(find_step(&trial, step_id)?.into())
    }

    async fn add_parameter(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        content: Json<ParameterContent>,
    ) -> Result<Parameter> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let step_id = parse_uuid(&step_id)?;

        let use_case_input = add_parameter::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            step_id,
            content: content.0,
        };

        let trial = add_parameter::execute(&mut uow, use_case_input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        // 追加されたパラメーターは Step の末尾に積まれる（domain::actions::trial::add_parameter の実装に依存）
        let step = find_step(&trial, step_id)?;
        let parameter = step.parameters().last().cloned().ok_or_else(|| {
            missing_after_use_case("parameter must be appended after add_parameter")
        })?;

        Ok(parameter.into())
    }

    async fn remove_parameter(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        parameter_id: ID,
    ) -> Result<Step> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let step_id = parse_uuid(&step_id)?;
        let parameter_id = parse_uuid(&parameter_id)?;

        let use_case_input = remove_parameter::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            step_id,
            parameter_id,
        };

        let trial = remove_parameter::execute(&mut uow, use_case_input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(find_step(&trial, step_id)?.into())
    }

    async fn update_parameter(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        parameter_id: ID,
        content: Json<ParameterContent>,
    ) -> Result<Parameter> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let step_id = parse_uuid(&step_id)?;
        let parameter_id = parse_uuid(&parameter_id)?;

        let use_case_input = update_parameter::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            step_id,
            parameter_id,
            content: content.0,
        };

        let trial = update_parameter::execute(&mut uow, use_case_input)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(find_parameter(&trial, step_id, parameter_id)?.into())
    }

    async fn complete_step(
        &self,
        ctx: &Context<'_>,
        trial_id: ID,
        step_id: ID,
        completed_at: Option<DateTime<FixedOffset>>,
    ) -> Result<Step> {
        let mut uow = ctx.create_unit_of_work()?;
        let trial_id = parse_uuid(&trial_id)?;
        let step_id = parse_uuid(&step_id)?;

        let use_case_input = complete_step::Input {
            user: ctx.current_user()?.clone(),
            trial_id,
            step_id,
            completed_at,
        };

        let return_scope = step_scope_from_look_ahead(ctx.look_ahead());

        let trial = complete_step::execute(&mut uow, use_case_input, return_scope)
            .await
            .map_err(|e| e.to_user_facing().extend())?;

        Ok(find_step(&trial, step_id)?.into())
    }
}
