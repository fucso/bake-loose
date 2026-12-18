//! テスト用スキーマビルダー
//!
//! `sqlx::test` マクロから渡される `PgPool` を使用して
//! テスト用の GraphQL スキーマを構築し、クエリを実行する。
//!
//! 既定のユーザーは `user_a()`。他のユーザーとして実行するときは `*_as` を使う。

use async_graphql::Request;
use bake_loose::domain::models::user::{User, UserId};
use bake_loose::presentation::graphql::build_schema;
use sqlx::PgPool;
use uuid::Uuid;

/// `tests/fixtures/projects.sql` が投入するユーザーと同じ
pub const USER_A_ID: Uuid = Uuid::from_u128(0xaaaaaaaa_aaaa_aaaa_aaaa_aaaaaaaaaaaa);
pub const USER_B_ID: Uuid = Uuid::from_u128(0xbbbbbbbb_bbbb_bbbb_bbbb_bbbbbbbbbbbb);

pub fn user_a() -> User {
    User::from_raw(UserId(USER_A_ID), "firebase-uid-a".to_string())
}

pub fn user_b() -> User {
    User::from_raw(UserId(USER_B_ID), "firebase-uid-b".to_string())
}

/// ユーザーが `users` にいなければ作る（認証ミドルウェアが初回リクエストで作るのと同じ状態にする）
async fn ensure_user(pool: &PgPool, user: &User) {
    sqlx::query("INSERT INTO users (id, firebase_uid) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(user.id().0)
        .bind(user.firebase_uid())
        .execute(pool)
        .await
        .expect("Failed to ensure test user");
}

/// 認証を通ったリクエストと同じ形（リクエストを送ったユーザーを持つ）のリクエストを作る
fn authenticated_request(query: &str, user: &User) -> Request {
    Request::new(query).data(user.clone())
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

/// GraphQL クエリを実行し、エラーを含むレスポンスを返す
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
    schema.execute(authenticated_request(query, user)).await
}
