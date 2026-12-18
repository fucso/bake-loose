//! 認証（Firebase ID トークンの検証）の統合テスト
//!
//! `create_app` を HTTP 経由で呼び、GraphQL の処理に入る前の拒否とユーザーの作成を確かめる。

mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use bake_loose::create_app;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

use support::{claims, jwks, now, signed_token, unsigned_token, valid_claims, PROJECT_ID};

const QUERY: &str = r#"{ "query": "{ projects { id } }" }"#;

fn app(pool: PgPool, project_id: &str, emulator: bool) -> Router {
    let verifier = TokenVerifier::with_static_keys(project_id.to_string(), emulator, jwks());
    create_app(pool, Arc::new(verifier))
}

async fn call(app: &Router, authorization: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(value) = authorization {
        request = request.header(header::AUTHORIZATION, value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(QUERY)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

async fn user_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn assert_rejected(app: &Router, pool: &PgPool, authorization: Option<&str>) {
    let (status, body) = call(app, authorization).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["errors"][0]["extensions"]["code"], "UNAUTHENTICATED");
    assert_eq!(
        user_count(pool).await,
        0,
        "拒否したリクエストでユーザーは作られない"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_request_without_token(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    assert_rejected(&app, &pool, None).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_non_bearer_authorization(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let token = signed_token(&valid_claims("uid-1"));
    assert_rejected(&app, &pool, Some(&format!("Basic {token}"))).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_tampered_token(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let token = signed_token(&valid_claims("uid-1"));
    // 署名済みのトークンの payload を別のユーザーに差し替える（署名はそのまま）
    let parts: Vec<&str> = token.split('.').collect();
    let forged_payload = base64_url(&valid_claims("someone-else").to_string());
    let tampered = format!("{}.{}.{}", parts[0], forged_payload, parts[2]);
    assert_rejected(&app, &pool, Some(&bearer(&tampered))).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_expired_token(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let token = signed_token(&claims("uid-1", PROJECT_ID, now() - 3600));
    assert_rejected(&app, &pool, Some(&bearer(&token))).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_token_for_other_audience(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let token = signed_token(&claims("uid-1", "demo-other-project", now() + 3600));
    assert_rejected(&app, &pool, Some(&bearer(&token))).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_token_with_other_issuer(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let mut forged = valid_claims("uid-1");
    forged["iss"] = json!("https://securetoken.google.com/demo-other-project");
    assert_rejected(&app, &pool, Some(&bearer(&signed_token(&forged)))).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_unsigned_token_with_expired_or_wrong_claims(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    for forged in [
        claims("uid-1", PROJECT_ID, now() - 3600),
        claims("uid-1", "demo-other-project", now() + 3600),
    ] {
        assert_rejected(&app, &pool, Some(&bearer(&unsigned_token(&forged)))).await;
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn test_accepts_valid_signed_token_and_creates_user_once(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, false);
    let token = bearer(&signed_token(&valid_claims("uid-1")));

    let (status, body) = call(&app, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["projects"], json!([]));
    assert_eq!(user_count(&pool).await, 1);

    let (status, _) = call(&app, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        user_count(&pool).await,
        1,
        "同じトークンで再度呼んでも増えない"
    );

    let stored: String = sqlx::query_scalar("SELECT firebase_uid FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, "uid-1");
}

#[sqlx::test(migrations = "./migrations")]
async fn test_creates_one_user_per_firebase_uid(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, false);
    for uid in ["uid-1", "uid-2"] {
        let (status, _) = call(&app, Some(&bearer(&signed_token(&valid_claims(uid))))).await;
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(user_count(&pool).await, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_concurrent_first_requests_create_one_user(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, false);
    let token = bearer(&signed_token(&valid_claims("uid-1")));

    let results = futures_join(&app, &token, 8).await;

    assert!(results.iter().all(|s| *s == StatusCode::OK));
    assert_eq!(user_count(&pool).await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_accepts_unsigned_token_in_emulator_mode_with_demo_project(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, true);
    let token = bearer(&unsigned_token(&valid_claims("emulator-uid")));

    let (status, _) = call(&app, Some(&token)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(user_count(&pool).await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_unsigned_token_when_emulator_mode_is_off(pool: PgPool) {
    let app = app(pool.clone(), PROJECT_ID, false);
    let token = bearer(&unsigned_token(&valid_claims("emulator-uid")));
    assert_rejected(&app, &pool, Some(&token)).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_unsigned_token_when_project_id_is_not_demo(pool: PgPool) {
    let app = app(pool.clone(), "real-project", true);
    let token = bearer(&unsigned_token(&claims(
        "emulator-uid",
        "real-project",
        now() + 3600,
    )));
    assert_rejected(&app, &pool, Some(&token)).await;
}

#[sqlx::test(migrations = "./migrations")]
async fn test_health_check_does_not_require_token(pool: PgPool) {
    let app = app(pool, PROJECT_ID, false);
    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

fn base64_url(s: &str) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    URL_SAFE_NO_PAD.encode(s)
}

async fn futures_join(app: &Router, token: &str, n: usize) -> Vec<StatusCode> {
    let mut handles = Vec::new();
    for _ in 0..n {
        let app = app.clone();
        let token = token.to_string();
        handles.push(tokio::spawn(
            async move { call(&app, Some(&token)).await.0 },
        ));
    }
    let mut statuses = Vec::new();
    for handle in handles {
        statuses.push(handle.await.unwrap());
    }
    statuses
}
