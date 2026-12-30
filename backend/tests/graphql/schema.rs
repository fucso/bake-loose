use async_graphql::Request;
use bake_loose::domain::models::user::{BrowserId, User, UserId};
use bake_loose::presentation::graphql::build_schema;
use sqlx::PgPool;
use uuid::Uuid;

/// `tests/fixtures/projects.sql` が投入するユーザーと同じ
pub const USER_A_ID: Uuid = Uuid::from_u128(0xaaaaaaaa_aaaa_aaaa_aaaa_aaaaaaaaaaaa);
pub const USER_B_ID: Uuid = Uuid::from_u128(0xbbbbbbbb_bbbb_bbbb_bbbb_bbbbbbbbbbbb);

pub fn user_a() -> User {
    logged_in(USER_A_ID)
}

pub fn user_b() -> User {
    logged_in(USER_B_ID)
}

fn logged_in(id: Uuid) -> User {
    User::logged_in(UserId(id), Some(BrowserId(TEST_BROWSER_ID)))
}

/// 認証ミドルウェアが初回リクエストで作るのと同じ状態にする
async fn ensure_user(pool: &PgPool, user: &User) {
    let id = user.id().expect("test user must be logged in").0;
    sqlx::query("INSERT INTO users (id, firebase_uid) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(format!("firebase-uid-{id}"))
        .execute(pool)
        .await
        .expect("Failed to ensure test user");
}

pub const TEST_BROWSER_ID: Uuid = Uuid::from_u128(0xb0b0b0b0_b0b0_b0b0_b0b0_b0b0b0b0b0b0);

pub async fn execute_graphql(pool: PgPool, query: &str) -> serde_json::Value {
    execute_graphql_as(pool, &user_a(), query).await
}

pub async fn execute_graphql_as(pool: PgPool, user: &User, query: &str) -> serde_json::Value {
    let response = execute_graphql_with_errors_as(pool, user, query).await;

    assert!(
        response.errors.is_empty(),
        "GraphQL errors: {:?}",
        response.errors
    );

    response.data.into_json().unwrap()
}

pub async fn execute_graphql_with_errors(pool: PgPool, query: &str) -> async_graphql::Response {
    execute_graphql_with_errors_as(pool, &user_a(), query).await
}

pub async fn execute_graphql_with_errors_as(
    pool: PgPool,
    user: &User,
    query: &str,
) -> async_graphql::Response {
    ensure_user(&pool, user).await;
    let schema = build_schema(pool);
    schema.execute(Request::new(query).data(user.clone())).await
}
