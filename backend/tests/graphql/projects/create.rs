//! `createProject` mutation tests

use sqlx::PgPool;
use uuid::Uuid;

use crate::graphql::schema::{
    execute_graphql, execute_graphql_as, execute_graphql_with_errors,
    execute_graphql_with_errors_as, user_a, user_b,
};

fn build_mutation(name: &str) -> String {
    format!(
        r#"
        mutation {{
            createProject(input: {{ name: "{}" }}) {{
                id
                name
            }}
        }}
    "#,
        name
    )
}

#[sqlx::test(migrations = "./migrations")]
async fn test_creates_project_successfully(pool: PgPool) {
    let query = build_mutation("新規プロジェクト");
    let data = execute_graphql(pool, &query).await;

    let project = &data["createProject"];
    assert_eq!(project["name"], "新規プロジェクト");

    let id_str = project["id"].as_str().unwrap();
    assert!(Uuid::parse_str(id_str).is_ok());
}

#[sqlx::test(migrations = "./migrations")]
async fn test_returns_error_for_empty_name(pool: PgPool) {
    let query = build_mutation("");
    let response = execute_graphql_with_errors(pool, &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "プロジェクト名を入力してください");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("VALIDATION_ERROR"))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn test_returns_error_for_too_long_name(pool: PgPool) {
    let long_name = "a".repeat(101);
    let query = build_mutation(&long_name);
    let response = execute_graphql_with_errors(pool, &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "100文字以内で入力してください");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("VALIDATION_ERROR"))
    );
}

#[sqlx::test(migrations = "./migrations", fixtures("../../fixtures/projects.sql"))]
async fn test_returns_error_for_duplicate_name(pool: PgPool) {
    let query = build_mutation("Test Project 1");
    let response = execute_graphql_with_errors(pool, &query).await;

    assert_eq!(response.errors.len(), 1);
    let error = &response.errors[0];
    assert_eq!(error.message, "同じ名前のプロジェクトが既に存在します");
    assert_eq!(
        error.extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("DUPLICATE_ERROR"))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn test_another_user_can_create_project_with_the_same_name(pool: PgPool) {
    let query = build_mutation("同じ名前");
    execute_graphql_as(pool.clone(), &user_a(), &query).await;

    let data = execute_graphql_as(pool.clone(), &user_b(), &query).await;

    assert_eq!(data["createProject"]["name"], "同じ名前");
}

#[sqlx::test(migrations = "./migrations")]
async fn test_same_user_cannot_create_project_with_the_same_name(pool: PgPool) {
    let query = build_mutation("同じ名前");
    execute_graphql_as(pool.clone(), &user_a(), &query).await;

    let response = execute_graphql_with_errors_as(pool, &user_a(), &query).await;

    assert_eq!(response.errors.len(), 1);
    assert_eq!(
        response.errors[0].extensions.as_ref().unwrap().get("code"),
        Some(&async_graphql::Value::from("DUPLICATE_ERROR"))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn test_created_project_belongs_to_the_logged_in_user(pool: PgPool) {
    execute_graphql_as(pool.clone(), &user_a(), &build_mutation("A の Project")).await;

    let mine = execute_graphql_as(pool.clone(), &user_a(), "{ projects { name } }").await;
    let theirs = execute_graphql_as(pool, &user_b(), "{ projects { name } }").await;

    assert_eq!(
        mine,
        serde_json::json!({ "projects": [{ "name": "A の Project" }] })
    );
    assert_eq!(theirs, serde_json::json!({ "projects": [] }));
}
