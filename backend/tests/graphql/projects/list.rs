//! projects クエリのテスト
//!
//! プロジェクト一覧取得クエリのリクエストレベルテスト。

use serde_json::json;
use sqlx::PgPool;

use crate::graphql::schema::{execute_graphql, execute_graphql_as, user_b};

#[sqlx::test(migrations = "./migrations")]
async fn test_returns_empty_list(pool: PgPool) {
    let data = execute_graphql(pool, "{ projects { id name } }").await;

    assert_eq!(data, json!({ "projects": [] }));
}

#[sqlx::test(migrations = "./migrations", fixtures("../../fixtures/projects.sql"))]
async fn test_returns_projects_from_fixture(pool: PgPool) {
    let data = execute_graphql(pool, "{ projects { id name } }").await;

    assert_eq!(
        data,
        json!({
            "projects": [
                {
                    "id": "11111111-1111-1111-1111-111111111111",
                    "name": "Test Project 1"
                },
                {
                    "id": "22222222-2222-2222-2222-222222222222",
                    "name": "Test Project 2"
                }
            ]
        })
    );
}

#[sqlx::test(migrations = "./migrations", fixtures("../../fixtures/projects.sql"))]
async fn test_returns_only_projects_of_the_logged_in_user(pool: PgPool) {
    execute_graphql_as(
        pool.clone(),
        &user_b(),
        r#"mutation { createProject(input: { name: "B の Project" }) { id } }"#,
    )
    .await;

    let as_a = execute_graphql(pool.clone(), "{ projects { name } }").await;
    let as_b = execute_graphql_as(pool, &user_b(), "{ projects { name } }").await;

    assert_eq!(
        as_a,
        json!({ "projects": [{ "name": "Test Project 1" }, { "name": "Test Project 2" }] })
    );
    assert_eq!(as_b, json!({ "projects": [{ "name": "B の Project" }] }));
}
