use serde_json::json;
use sqlx::PgPool;

use crate::graphql::schema::{execute_graphql, execute_graphql_with_errors};

const TRIAL_ID: &str = "33333333-3333-3333-3333-333333333333";
const COMPLETED_TRIAL_ID: &str = "66666666-6666-6666-6666-666666666666";

/// steps.sql の Trial 1 の工程は 2 件目が未完了。完了可能な状態にする
async fn complete_all_steps(pool: &PgPool) {
    sqlx::query("UPDATE steps SET completed_at = NOW() WHERE completed_at IS NULL")
        .execute(pool)
        .await
        .unwrap();
}

/// `updateTrial` と同様、書き込み範囲（`Trial`）だけで find すると
/// `steps` が空配列で返る退行の回帰テスト
#[sqlx::test(
    migrations = "./migrations",
    fixtures(
        "../../fixtures/projects.sql",
        "../../fixtures/trials.sql",
        "../../fixtures/steps.sql"
    )
)]
async fn test_returns_steps_and_parameters_when_selected(pool: PgPool) {
    complete_all_steps(&pool).await;
    let query = format!(
        r#"
        mutation {{
            completeTrial(id: "{TRIAL_ID}") {{
                status
                steps {{
                    id
                    parameters {{ id }}
                }}
            }}
        }}
        "#
    );
    let data = execute_graphql(pool, &query).await;

    assert_eq!(
        data,
        json!({
            "completeTrial": {
                "status": "COMPLETED",
                "steps": [
                    {
                        "id": "77777777-7777-7777-7777-777777777777",
                        "parameters": [
                            { "id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaa1" },
                            { "id": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaa2" }
                        ]
                    },
                    {
                        "id": "88888888-8888-8888-8888-888888888888",
                        "parameters": [
                            { "id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbb1" },
                            { "id": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbb2" }
                        ]
                    }
                ]
            }
        })
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures(
        "../../fixtures/projects.sql",
        "../../fixtures/trials.sql",
        "../../fixtures/steps.sql"
    )
)]
async fn test_completes_trial_successfully(pool: PgPool) {
    complete_all_steps(&pool).await;
    let query = format!(
        r#"
        mutation {{
            completeTrial(id: "{TRIAL_ID}") {{
                status
            }}
        }}
        "#
    );
    let data = execute_graphql(pool, &query).await;

    assert_eq!(data["completeTrial"]["status"], "COMPLETED");
}

#[sqlx::test(migrations = "./migrations", fixtures("../../fixtures/projects.sql"))]
async fn test_returns_not_found_error(pool: PgPool) {
    let query = r#"
        mutation {
            completeTrial(id: "00000000-0000-0000-0000-000000000000") {
                id
            }
        }
    "#;
    let response = execute_graphql_with_errors(pool, query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "指定されたTrialが見つかりません");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("NOT_FOUND"))
    );
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn test_returns_error_when_already_completed(pool: PgPool) {
    let query = format!(
        r#"
        mutation {{
            completeTrial(id: "{COMPLETED_TRIAL_ID}") {{
                id
            }}
        }}
        "#
    );
    let response = execute_graphql_with_errors(pool, &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "Trialは既に完了しています");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("VALIDATION_ERROR"))
    );
}

/// 返却フィールドに steps を含めない場合も、工程を読み込んで判定する
#[sqlx::test(
    migrations = "./migrations",
    fixtures("../../fixtures/projects.sql", "../../fixtures/trials.sql")
)]
async fn test_rejects_trial_without_steps(pool: PgPool) {
    let query = format!(r#"mutation {{ completeTrial(id: "{TRIAL_ID}") {{ id }} }}"#);
    let response = execute_graphql_with_errors(pool.clone(), &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "工程が1件もないTrialは完了にできません");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("VALIDATION_ERROR"))
    );
    assert_trial_status(&pool, "in_progress").await;
}

#[sqlx::test(
    migrations = "./migrations",
    fixtures(
        "../../fixtures/projects.sql",
        "../../fixtures/trials.sql",
        "../../fixtures/steps.sql"
    )
)]
async fn test_rejects_trial_with_incomplete_step(pool: PgPool) {
    let query = format!(r#"mutation {{ completeTrial(id: "{TRIAL_ID}") {{ id }} }}"#);
    let response = execute_graphql_with_errors(pool.clone(), &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "未完了の工程があるTrialは完了にできません");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("VALIDATION_ERROR"))
    );
    assert_trial_status(&pool, "in_progress").await;
}

async fn assert_trial_status(pool: &PgPool, expected: &str) {
    let status: String = sqlx::query_scalar("SELECT status::text FROM trials WHERE id = $1::uuid")
        .bind(TRIAL_ID)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(status, expected);
}
