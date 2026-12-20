use async_graphql::Request;
use bake_loose::domain::models::user::User;
use bake_loose::presentation::graphql::build_schema;
use sqlx::PgPool;

/// 認証を通ったリクエストと同じ形（リクエストを送ったユーザーを持つ）のリクエストを作る
fn authenticated_request(query: &str) -> Request {
    Request::new(query).data(User::new("test-firebase-uid".to_string()))
}

pub async fn execute_graphql(pool: PgPool, query: &str) -> serde_json::Value {
    let schema = build_schema(pool);
    let response = schema.execute(authenticated_request(query)).await;

    assert!(
        response.errors.is_empty(),
        "GraphQL errors: {:?}",
        response.errors
    );

    response.data.into_json().unwrap()
}

pub async fn execute_graphql_with_errors(pool: PgPool, query: &str) -> async_graphql::Response {
    let schema = build_schema(pool);
    schema.execute(authenticated_request(query)).await
}
