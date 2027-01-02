//! `testing::create_app` を通る HTTP のリクエストで、body の大きさの上限を確かめる

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use bake_loose::global::Resources;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::testing;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

use super::helpers::{add_image_operation, image_row_count, jpeg_of_len};
use crate::graphql::schema::multipart_body;
use crate::support::{jwks, object_storage, signed_token, valid_claims, PROJECT_ID};

const MAX_BYTES: usize = 5 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 6 * 1024 * 1024;

fn app(pool: PgPool) -> Router {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), false, jwks());
    testing::create_app(Resources {
        pool,
        token_verifier: Arc::new(verifier),
        object_storage: Arc::new(object_storage()),
    })
}

async fn post(
    app: &Router,
    content_type: &str,
    body: Vec<u8>,
    declare_length: bool,
) -> (StatusCode, Value) {
    let mut request = Request::post("/graphql")
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::AUTHORIZATION,
            format!("Bearer {}", signed_token(&valid_claims("uid-1"))),
        );
    if declare_length {
        request = request.header(header::CONTENT_LENGTH, body.len());
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn query(app: &Router, query: &str) -> Value {
    let body = json!({ "query": query }).to_string().into_bytes();
    let (status, response) = post(app, "application/json", body, true).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response["data"].clone()
}

async fn create_trial(app: &Router) -> String {
    let project = query(
        app,
        r#"mutation { createProject(input: { name: "食パン" }) { id } }"#,
    )
    .await;
    let project_id = project["createProject"]["id"].as_str().unwrap();
    let trial = query(
        app,
        &format!(r#"mutation {{ createTrial(input: {{ projectId: "{project_id}" }}) {{ id }} }}"#),
    )
    .await;
    trial["createTrial"]["id"].as_str().unwrap().to_string()
}

async fn upload(app: &Router, trial_id: &str, file: &[u8]) -> (StatusCode, Value) {
    let (_, query, variables) = add_image_operation(trial_id, None);
    let (content_type, body) = multipart_body(&query, variables, file);
    post(app, &content_type, body, true).await
}

#[sqlx::test(migrations = "./migrations")]
async fn image_of_exactly_the_size_limit_is_accepted(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = create_trial(&app).await;
    let file = jpeg_of_len(MAX_BYTES);

    let (status, response) = upload(&app, &trial_id, &file).await;

    assert_eq!(status, StatusCode::OK, "{response}");
    let url = response["data"]["addTrialImage"]["url"]
        .as_str()
        .unwrap_or_else(|| panic!("{response}"));
    let stored = reqwest::get(url).await.unwrap().bytes().await.unwrap();
    assert!(stored == file, "保存した中身が、送った画像と違う");
}

#[sqlx::test(migrations = "./migrations")]
async fn image_over_the_size_limit_returns_its_code(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = create_trial(&app).await;

    let (status, response) = upload(&app, &trial_id, &jpeg_of_len(MAX_BYTES + 1)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        response["errors"][0]["extensions"]["code"],
        "IMAGE_TOO_LARGE"
    );
    assert_eq!(image_row_count(&pool).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn body_over_the_request_limit_is_refused_with_or_without_content_length(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = create_trial(&app).await;
    let (_, query, variables) = add_image_operation(&trial_id, None);
    let (content_type, body) = multipart_body(&query, variables, &jpeg_of_len(MAX_BODY_BYTES));

    let (declared, response) = post(&app, &content_type, body.clone(), true).await;
    let (streamed, _) = post(&app, &content_type, body, false).await;

    assert_eq!(declared, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        response["errors"][0]["extensions"]["code"], "IMAGE_TOO_LARGE",
        "{response}"
    );
    // 長さを宣言しない body は、読んでいる途中で打ち切られる
    assert!(streamed.is_client_error(), "{streamed}");
    assert_eq!(image_row_count(&pool).await, 0);
}

/// multipart ではないリクエストで、Upload の変数にファイルの参照を書いても、接続を切らずにエラーを返す
#[sqlx::test(migrations = "./migrations")]
async fn upload_variable_in_a_json_request_returns_an_error_response(pool: PgPool) {
    let app = app(pool.clone());
    let trial_id = create_trial(&app).await;
    let (_, query, _) = add_image_operation(&trial_id, None);
    let body = json!({ "query": query, "variables": { "trialId": trial_id, "image": "#__graphql_file__:0" } })
        .to_string()
        .into_bytes();

    let (status, _) = post(&app, "application/json", body, true).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(image_row_count(&pool).await, 0);
}
