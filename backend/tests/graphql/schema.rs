use std::sync::Arc;

use async_graphql::Request;
use bake_loose::domain::models::trial_review::BrowserId;
use bake_loose::domain::models::user::{User, UserId};
use bake_loose::global::{self, Resources};
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::presentation::graphql::build_schema;
use jsonwebtoken::jwk::JwkSet;
use sqlx::PgPool;
use uuid::Uuid;

/// `tests/fixtures/projects.sql` が投入するユーザーと同じ
pub const USER_A_ID: Uuid = Uuid::from_u128(0xaaaaaaaa_aaaa_aaaa_aaaa_aaaaaaaaaaaa);
pub const USER_B_ID: Uuid = Uuid::from_u128(0xbbbbbbbb_bbbb_bbbb_bbbb_bbbbbbbbbbbb);

pub fn user_a() -> User {
    User::from_raw(UserId(USER_A_ID))
}

pub fn user_b() -> User {
    User::from_raw(UserId(USER_B_ID))
}

pub fn resources_without_keys(pool: PgPool) -> Resources {
    let token_verifier =
        TokenVerifier::with_static_keys("test".into(), false, JwkSet { keys: vec![] });
    Resources {
        pool,
        token_verifier: Arc::new(token_verifier),
    }
}

/// 認証ミドルウェアが初回リクエストで作るのと同じ状態にする
async fn ensure_user(pool: &PgPool, user: &User) {
    sqlx::query("INSERT INTO users (id, firebase_uid) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(user.id().0)
        .bind(format!("firebase-uid-{}", user.id().0))
        .execute(pool)
        .await
        .expect("Failed to ensure test user");
}

pub const TEST_BROWSER_ID: Uuid = Uuid::from_u128(0xb0b0b0b0_b0b0_b0b0_b0b0_b0b0b0b0b0b0);

fn authenticated_request(query: &str, user: &User, browser_id: Option<BrowserId>) -> Request {
    let request = Request::new(query).data(user.clone());
    match browser_id {
        Some(id) => request.data(id),
        None => request,
    }
}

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
    execute_graphql_with_browser_id(pool, user, Some(BrowserId(TEST_BROWSER_ID)), query).await
}

pub async fn execute_graphql_with_browser_id(
    pool: PgPool,
    user: &User,
    browser_id: Option<BrowserId>,
    query: &str,
) -> async_graphql::Response {
    ensure_user(&pool, user).await;
    let schema = build_schema();
    let request = authenticated_request(query, user, browser_id);
    global::scope(resources_without_keys(pool), schema.execute(request)).await
}
