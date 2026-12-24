use async_graphql::dataloader::{DataLoader, NoCache};
use async_graphql::{Context, Enum, InputObject, Json, MaybeUndefined, Object, Result, ID};
use chrono::{DateTime, FixedOffset};

use crate::domain::models::parameter::{Parameter as DomainParameter, ParameterContent};
use crate::domain::models::step::Step as DomainStep;
use crate::domain::models::trial::review_summary::ReviewSummary;
use crate::domain::models::trial::{Trial as DomainTrial, TrialStatus as DomainTrialStatus};
use crate::presentation::graphql::context::ContextExt;
use crate::presentation::graphql::loader::ReviewSummaryLoader;

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum TrialStatus {
    InProgress,
    Completed,
}

impl From<DomainTrialStatus> for TrialStatus {
    fn from(status: DomainTrialStatus) -> Self {
        match status {
            DomainTrialStatus::InProgress => TrialStatus::InProgress,
            DomainTrialStatus::Completed => TrialStatus::Completed,
        }
    }
}

#[derive(Enum, Copy, Clone, Debug, Eq, PartialEq)]
pub enum ParameterType {
    KeyValue,
    Duration,
    TimeMarker,
    Text,
}

impl From<&ParameterContent> for ParameterType {
    fn from(content: &ParameterContent) -> Self {
        // バリアント追加時にコンパイルエラーで検知するためワイルドカードを使わない
        match content {
            ParameterContent::KeyValue { .. } => ParameterType::KeyValue,
            ParameterContent::Duration { .. } => ParameterType::Duration,
            ParameterContent::TimeMarker { .. } => ParameterType::TimeMarker,
            ParameterContent::Text { .. } => ParameterType::Text,
        }
    }
}

pub struct Parameter(pub DomainParameter);

#[Object]
impl Parameter {
    async fn id(&self) -> ID {
        ID(self.0.id().0.to_string())
    }

    async fn parameter_type(&self) -> ParameterType {
        ParameterType::from(self.0.content())
    }

    async fn content(&self) -> Json<ParameterContent> {
        Json(self.0.content().clone())
    }
}

impl From<DomainParameter> for Parameter {
    fn from(parameter: DomainParameter) -> Self {
        Self(parameter)
    }
}

pub struct Step(pub DomainStep);

#[Object]
impl Step {
    async fn id(&self) -> ID {
        ID(self.0.id().0.to_string())
    }

    async fn name(&self) -> &str {
        self.0.name()
    }

    async fn position(&self) -> i16 {
        self.0.position()
    }

    /// 開始日時（JST）
    async fn started_at(&self) -> Option<DateTime<FixedOffset>> {
        self.0.started_at().copied().map(|d| d.into_fixed_offset())
    }

    /// 完了日時（JST）
    async fn completed_at(&self) -> Option<DateTime<FixedOffset>> {
        self.0
            .completed_at()
            .copied()
            .map(|d| d.into_fixed_offset())
    }

    async fn is_completed(&self) -> bool {
        self.0.is_completed()
    }

    async fn parameters(&self) -> Vec<Parameter> {
        self.0
            .parameters()
            .iter()
            .cloned()
            .map(Parameter::from)
            .collect()
    }
}

impl From<DomainStep> for Step {
    fn from(step: DomainStep) -> Self {
        Self(step)
    }
}

pub struct Trial(pub DomainTrial);

impl Trial {
    async fn review_summary(&self, ctx: &Context<'_>) -> Result<ReviewSummary> {
        let loader = ctx.data::<DataLoader<ReviewSummaryLoader, NoCache>>()?;
        let key = (ctx.current_user()?.id().clone(), self.0.id().clone());
        Ok(loader.load_one(key).await?.unwrap_or_default())
    }
}

#[Object]
impl Trial {
    async fn id(&self) -> ID {
        ID(self.0.id().0.to_string())
    }

    async fn project_id(&self) -> ID {
        ID(self.0.project_id().0.to_string())
    }

    async fn name(&self) -> Option<&str> {
        self.0.name()
    }

    async fn memo(&self) -> Option<&str> {
        self.0.memo()
    }

    async fn status(&self) -> TrialStatus {
        (*self.0.status()).into()
    }

    /// 完了日時（JST）
    async fn completed_at(&self) -> Option<DateTime<FixedOffset>> {
        self.0
            .completed_at()
            .copied()
            .map(|d| d.into_fixed_offset())
    }

    async fn steps(&self) -> Vec<Step> {
        self.0.steps().iter().cloned().map(Step::from).collect()
    }

    /// ログイン中のユーザー自身の星（0〜5）。未レビューなら null で、星0とは区別する
    async fn my_rating(&self, ctx: &Context<'_>) -> Result<Option<i32>> {
        Ok(self.review_summary(ctx).await?.my_rating.map(i32::from))
    }

    /// 他の人のレビューの件数。未ログインの人のレビューも含む
    async fn other_review_count(&self, ctx: &Context<'_>) -> Result<i32> {
        Ok(self.review_summary(ctx).await?.others_count as i32)
    }

    /// 自分のレビューを他の人の2件分として数えた加重平均。レビューが1件もなければ null
    async fn weighted_average_rating(&self, ctx: &Context<'_>) -> Result<Option<f64>> {
        Ok(self.review_summary(ctx).await?.weighted_average)
    }
}

impl From<DomainTrial> for Trial {
    fn from(trial: DomainTrial) -> Self {
        Self(trial)
    }
}

#[derive(InputObject)]
pub struct CreateTrialInput {
    pub project_id: ID,
    pub name: Option<String>,
    pub memo: Option<String>,
}

/// 未指定（undefined）のフィールドは変更なし、null 指定でクリアする。
#[derive(InputObject)]
pub struct UpdateTrialInput {
    pub name: MaybeUndefined<String>,
    pub memo: MaybeUndefined<String>,
}

#[derive(InputObject)]
pub struct AddStepInput {
    pub name: String,
    pub started_at: Option<DateTime<FixedOffset>>,
}

/// `started_at` は未指定（undefined）で変更なし、null 指定でクリアする。
#[derive(InputObject)]
pub struct UpdateStepInput {
    pub name: Option<String>,
    pub started_at: MaybeUndefined<DateTime<FixedOffset>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::parameter::{DurationUnit, DurationValue, ParameterValue};

    #[test]
    fn test_parameter_type_from_parameter_content() {
        let cases = [
            (
                ParameterContent::KeyValue {
                    key: "強力粉".to_string(),
                    value: ParameterValue::Quantity {
                        amount: 300.0,
                        unit: "g".to_string(),
                    },
                },
                ParameterType::KeyValue,
            ),
            (
                ParameterContent::Duration {
                    duration: DurationValue::new(90.0, DurationUnit::Minute),
                    note: "一次発酵".to_string(),
                },
                ParameterType::Duration,
            ),
            (
                ParameterContent::TimeMarker {
                    at: DurationValue::new(30.0, DurationUnit::Minute),
                    note: "焼成開始から".to_string(),
                },
                ParameterType::TimeMarker,
            ),
            (
                ParameterContent::Text {
                    value: "打ち粉を追加".to_string(),
                },
                ParameterType::Text,
            ),
        ];

        for (content, expected) in cases {
            assert_eq!(ParameterType::from(&content), expected);
        }
    }
}
