//! `X-Browser-Id` ヘッダーが、HTTP から `rateTrial` のレビューまで届くことを確かめる。

mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request};
use axum::Router;
use bake_loose::create_app;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use support::{jwks, signed_token, valid_claims, PROJECT_ID};

const FIREBASE_UID: &str = "uid-browser-id";

fn app(pool: PgPool) -> Router {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), true, jwks());
    create_app(pool, Arc::new(verifier))
}

async fn call(app: &Router, query: &str, browser_id: Option<&str>) -> Value {
    let token = signed_token(&valid_claims(FIREBASE_UID));
    let mut request = Request::builder()
        .method("POST")
        .uri("/graphql")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    if let Some(value) = browser_id {
        request = request.header("X-Browser-Id", value);
    }
    let body = json!({ "query": query }).to_string();
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// ログイン中のユーザーが所有する、完成した Trial を作る
async fn seed_completed_trial(app: &Router, pool: &PgPool) -> Uuid {
    call(app, "{ projects { id } }", None).await;
    let owner: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE firebase_uid = $1")
        .bind(FIREBASE_UID)
        .fetch_one(pool)
        .await
        .unwrap();
    let project_id = Uuid::new_v4();
    sqlx::query("INSERT INTO projects (id, owner_id, name) VALUES ($1, $2, 'P')")
        .bind(project_id)
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
    let trial_id = Uuid::new_v4();
    sqlx::query("INSERT INTO trials (id, project_id, status) VALUES ($1, $2, 'completed')")
        .bind(trial_id)
        .bind(project_id)
        .execute(pool)
        .await
        .unwrap();
    trial_id
}

fn rate(trial_id: Uuid) -> String {
    format!(r#"mutation {{ rateTrial(trialId: "{trial_id}", rating: 4) {{ myRating }} }}"#)
}

async fn review_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM trial_reviews")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn test_stores_the_browser_id_from_the_header(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_completed_trial(&app, &pool).await;
    let browser_id = Uuid::new_v4();

    let body = call(&app, &rate(trial_id), Some(&browser_id.to_string())).await;

    assert_eq!(body, json!({ "data": { "rateTrial": { "myRating": 4 } } }));
    let stored: Uuid = sqlx::query_scalar("SELECT browser_id FROM trial_reviews")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, browser_id);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_rejects_missing_or_malformed_header(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_completed_trial(&app, &pool).await;

    for header_value in [None, Some("not-a-uuid"), Some("")] {
        let body = call(&app, &rate(trial_id), header_value).await;
        assert_eq!(
            body["errors"][0]["extensions"]["code"], "VALIDATION_ERROR",
            "{header_value:?}"
        );
    }
    assert_eq!(review_count(&pool).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_browser_id_is_not_exposed_in_the_schema(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = seed_completed_trial(&app, &pool).await;

    let body = call(
        &app,
        &format!(r#"{{ trial(id: "{trial_id}") {{ browserId }} }}"#),
        None,
    )
    .await;

    assert!(body["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("browserId"));
}
