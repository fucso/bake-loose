//! mutation も戻り値として要求されたレイヤーを scope に含めないと、
//! DB にデータがあってもレスポンスが空配列になる。

use async_graphql::Lookahead;

use crate::ports::scope::trial_scope::TrialScope;
use crate::use_case::trial_review::attach_summaries::ReviewSummaryRequest;

/// `steps { parameters { ... } }` まで要求されていれば `Parameter`、
/// `steps { ... }` のみ（`parameters` 未選択）なら `Step`、
/// `steps` 自体が選択されていなければ `Trial` とする。
pub fn trial_scope_from_look_ahead(look_ahead: Lookahead<'_>) -> TrialScope {
    let steps = look_ahead.field("steps");
    if !steps.exists() {
        return TrialScope::Trial;
    }

    if steps.field("parameters").exists() {
        TrialScope::Parameter
    } else {
        TrialScope::Step
    }
}

/// レビューの集計を返すフィールドが 1 つでも選択されていれば `Include` とする。
pub fn review_summary_request_from_look_ahead(look_ahead: Lookahead<'_>) -> ReviewSummaryRequest {
    let selected = ["myRating", "otherReviewCount", "weightedAverageRating"]
        .into_iter()
        .any(|field| look_ahead.field(field).exists());
    if selected {
        ReviewSummaryRequest::Include
    } else {
        ReviewSummaryRequest::Skip
    }
}

/// Step を返す時点で Trial 集約の Step レイヤーは必須のため最低でも `Step`、
/// `parameters` まで要求されていれば `Parameter` とする。
pub fn step_scope_from_look_ahead(look_ahead: Lookahead<'_>) -> TrialScope {
    if look_ahead.field("parameters").exists() {
        TrialScope::Parameter
    } else {
        TrialScope::Step
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_graphql::{Context, EmptyMutation, EmptySubscription, Object, Schema, SimpleObject};

    use super::*;

    type RecordedScopes = Arc<Mutex<Vec<TrialScope>>>;
    type RecordedRequests = Arc<Mutex<Vec<ReviewSummaryRequest>>>;

    #[derive(Default, SimpleObject)]
    #[graphql(name = "Parameter")]
    struct TestParameter {
        id: String,
    }

    #[derive(Default, SimpleObject)]
    #[graphql(name = "Step")]
    struct TestStep {
        id: String,
        parameters: Vec<TestParameter>,
    }

    #[derive(Default, SimpleObject)]
    #[graphql(name = "Trial")]
    struct TestTrial {
        id: String,
        steps: Vec<TestStep>,
        my_rating: Option<i32>,
        other_review_count: i32,
        weighted_average_rating: Option<f64>,
    }

    struct TestQuery;

    #[Object]
    impl TestQuery {
        async fn trial(&self, ctx: &Context<'_>) -> TestTrial {
            record_scope(ctx, trial_scope_from_look_ahead(ctx.look_ahead()));
            TestTrial::default()
        }

        async fn rated_trial(&self, ctx: &Context<'_>) -> TestTrial {
            ctx.data_unchecked::<RecordedRequests>()
                .lock()
                .unwrap()
                .push(review_summary_request_from_look_ahead(ctx.look_ahead()));
            TestTrial::default()
        }

        async fn step(&self, ctx: &Context<'_>) -> TestStep {
            record_scope(ctx, step_scope_from_look_ahead(ctx.look_ahead()));
            TestStep::default()
        }
    }

    fn record_scope(ctx: &Context<'_>, scope: TrialScope) {
        ctx.data_unchecked::<RecordedScopes>()
            .lock()
            .unwrap()
            .push(scope);
    }

    async fn scope_of(query: &str) -> TrialScope {
        let recorded: RecordedScopes = Arc::new(Mutex::new(Vec::new()));
        let schema = Schema::build(TestQuery, EmptyMutation, EmptySubscription)
            .data(recorded.clone())
            .finish();

        let response = schema.execute(query).await;
        assert!(
            response.errors.is_empty(),
            "GraphQL errors: {:?}",
            response.errors
        );

        let scopes = recorded.lock().unwrap();
        assert_eq!(scopes.len(), 1, "scope の記録は1件のみを想定: {scopes:?}");
        scopes[0]
    }

    #[tokio::test]
    async fn test_trial_scope_is_trial_only_when_steps_not_selected() {
        assert_eq!(scope_of("{ trial { id } }").await, TrialScope::Trial);
    }

    #[tokio::test]
    async fn test_trial_scope_is_with_steps_when_only_steps_selected() {
        assert_eq!(
            scope_of("{ trial { steps { id } } }").await,
            TrialScope::Step
        );
    }

    #[tokio::test]
    async fn test_trial_scope_is_full_when_parameters_selected() {
        assert_eq!(
            scope_of("{ trial { steps { parameters { id } } } }").await,
            TrialScope::Parameter
        );
    }

    #[tokio::test]
    async fn test_trial_scope_is_full_when_parameters_selected_via_fragment() {
        // urql / Apollo の codegen が生成する名前付きフラグメント経由の選択でも
        // Lookahead がフラグメントを解決できることを固定する
        let query = r#"query {
            trial { steps { ...StepFields } }
        }
        fragment StepFields on Step {
            id
            parameters { id }
        }"#;

        assert_eq!(scope_of(query).await, TrialScope::Parameter);
    }

    #[tokio::test]
    async fn test_trial_scope_is_full_when_steps_selected_via_inline_fragment() {
        let query = "{ trial { ... on Trial { steps { parameters { id } } } } }";

        assert_eq!(scope_of(query).await, TrialScope::Parameter);
    }

    #[tokio::test]
    async fn test_trial_scope_is_full_when_only_one_aliased_steps_selects_parameters() {
        // エイリアスで同名フィールドを重複選択した場合、先に現れる選択だけを見ると
        // Step へ縮退してしまうため、すべての選択がまとめて走査されることを検証する
        let query = "{ trial { a: steps { id } b: steps { parameters { id } } } }";

        assert_eq!(scope_of(query).await, TrialScope::Parameter);
    }

    #[tokio::test]
    async fn test_step_scope_is_with_steps_when_parameters_not_selected() {
        assert_eq!(scope_of("{ step { id } }").await, TrialScope::Step);
    }

    #[tokio::test]
    async fn test_step_scope_is_full_when_parameters_selected() {
        assert_eq!(
            scope_of("{ step { parameters { id } } }").await,
            TrialScope::Parameter
        );
    }

    #[tokio::test]
    async fn test_step_scope_is_full_when_parameters_selected_via_fragment() {
        let query = r#"query {
            step { ...StepFields }
        }
        fragment StepFields on Step {
            id
            parameters { id }
        }"#;

        assert_eq!(scope_of(query).await, TrialScope::Parameter);
    }

    async fn request_of(query: &str) -> ReviewSummaryRequest {
        let recorded: RecordedRequests = Arc::new(Mutex::new(Vec::new()));
        let schema = Schema::build(TestQuery, EmptyMutation, EmptySubscription)
            .data(recorded.clone())
            .finish();

        let response = schema.execute(query).await;
        assert!(
            response.errors.is_empty(),
            "GraphQL errors: {:?}",
            response.errors
        );

        let requests = recorded.lock().unwrap();
        assert_eq!(requests.len(), 1);
        requests[0]
    }

    #[tokio::test]
    async fn test_review_summary_is_skipped_when_no_summary_field_selected() {
        assert_eq!(
            request_of("{ ratedTrial { id steps { id } } }").await,
            ReviewSummaryRequest::Skip
        );
    }

    #[tokio::test]
    async fn test_review_summary_is_included_when_any_summary_field_selected() {
        for field in ["myRating", "otherReviewCount", "weightedAverageRating"] {
            let query = format!("{{ ratedTrial {{ {field} }} }}");
            assert_eq!(
                request_of(&query).await,
                ReviewSummaryRequest::Include,
                "{field}"
            );
        }
    }

    #[tokio::test]
    async fn test_review_summary_is_included_when_selected_via_fragment() {
        let query = r#"query {
            ratedTrial { ...Rating }
        }
        fragment Rating on Trial {
            myRating
        }"#;

        assert_eq!(request_of(query).await, ReviewSummaryRequest::Include);
    }
}
