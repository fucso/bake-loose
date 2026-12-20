use bake_loose::presentation::graphql::build_schema;
use sqlx::PgPool;

pub async fn execute_graphql(pool: PgPool, query: &str) -> serde_json::Value {
    let schema = build_schema(pool);
    let response = schema.execute(query).await;

    assert!(
        response.errors.is_empty(),
        "GraphQL errors: {:?}",
        response.errors
    );

    response.data.into_json().unwrap()
}

pub async fn execute_graphql_with_errors(pool: PgPool, query: &str) -> async_graphql::Response {
    let schema = build_schema(pool);
    schema.execute(query).await
}
