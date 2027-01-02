mod support;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderValue, Method, Request, StatusCode};
use axum::response::Response;
use bake_loose::global::Resources;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::{testing, AppConfig};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

use support::{jwks, PROJECT_ID};

const ALLOWED: &str = "https://app.example.com";

async fn send(pool: PgPool, config: AppConfig, request: Request<Body>) -> Response {
    let verifier = TokenVerifier::with_static_keys(PROJECT_ID.to_string(), false, jwks());
    let resources = Resources {
        pool,
        token_verifier: Arc::new(verifier),
    };
    testing::create_app(resources, config)
        .oneshot(request)
        .await
        .unwrap()
}

fn config(origins: &[&'static str], graphiql_enabled: bool) -> AppConfig {
    AppConfig {
        cors_allowed_origins: origins
            .iter()
            .map(|o| HeaderValue::from_static(o))
            .collect(),
        graphiql_enabled,
    }
}

fn preflight(origin: &str) -> Request<Body> {
    Request::builder()
        .method(Method::OPTIONS)
        .uri("/graphql")
        .header(header::ORIGIN, origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(
            header::ACCESS_CONTROL_REQUEST_HEADERS,
            "authorization,content-type",
        )
        .body(Body::empty())
        .unwrap()
}

fn allow_origin(response: &Response) -> Option<&HeaderValue> {
    response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
}

async fn get_graphql(pool: PgPool, graphiql_enabled: bool) -> (StatusCode, String) {
    let request = Request::get("/graphql").body(Body::empty()).unwrap();
    let response = send(pool, config(&[], graphiql_enabled), request).await;
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[sqlx::test(migrations = "./migrations")]
async fn test_allows_listed_origin(pool: PgPool) {
    let response = send(pool, config(&[ALLOWED], false), preflight(ALLOWED)).await;

    assert_eq!(
        allow_origin(&response),
        Some(&HeaderValue::from_static(ALLOWED))
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn test_does_not_allow_unlisted_origin(pool: PgPool) {
    let request = preflight("https://evil.example.com");

    let response = send(pool, config(&[ALLOWED], false), request).await;

    assert_eq!(allow_origin(&response), None);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_allows_no_origin_when_none_is_configured(pool: PgPool) {
    let response = send(pool, config(&[], false), preflight(ALLOWED)).await;

    assert_eq!(allow_origin(&response), None);
}

#[sqlx::test(migrations = "./migrations")]
async fn test_graphiql_is_not_served_when_disabled(pool: PgPool) {
    let (status, body) = get_graphql(pool, false).await;

    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(!body.contains("GraphiQL"));
}

#[sqlx::test(migrations = "./migrations")]
async fn test_graphiql_is_served_when_enabled(pool: PgPool) {
    let (status, body) = get_graphql(pool, true).await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("GraphiQL"));
}
