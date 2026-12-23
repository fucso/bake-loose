pub mod constant;
pub mod domain;
pub mod infrastructure;
pub mod ports;
pub mod presentation;
pub mod repository;
pub mod use_case;

use std::sync::Arc;

use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::extract::{Request, State};
use axum::handler::Handler;
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};

use crate::domain::models::trial_review::BrowserId;
use crate::domain::models::user::User;
use crate::infrastructure::firebase_auth::TokenVerifier;
use crate::presentation::graphql::public_operations::is_public_document;
use crate::presentation::graphql::{build_schema, AppSchema, GraphQLError};
use crate::repository::PgUnitOfWork;
use crate::use_case::trial_review::claim_guest_reviews;
use crate::use_case::user::ensure_user;
use async_graphql::ErrorExtensions;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub message: String,
}

pub fn create_app(pool: PgPool, verifier: Arc<TokenVerifier>) -> Router {
    let schema = build_schema(pool.clone());
    let auth = AuthState { pool, verifier };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health_check))
        .route("/", get(health_check))
        .route(
            "/graphql",
            get(graphql_playground)
                .post(graphql_handler.layer(middleware::from_fn_with_state(auth, authenticate))),
        )
        .layer(axum::extract::Extension(schema))
        .layer(cors)
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        message: "bake-loose backend is running".to_string(),
    })
}

#[derive(Clone)]
struct AuthState {
    pool: PgPool,
    verifier: Arc<TokenVerifier>,
}

async fn authenticate(State(auth): State<AuthState>, mut req: Request, next: Next) -> Response {
    if !req.headers().contains_key(header::AUTHORIZATION) {
        req.extensions_mut().insert(Caller(None));
        return next.run(req).await;
    }
    let Some(token) = bearer_token(&req) else {
        return unauthenticated();
    };
    let firebase_uid = match auth.verifier.verify(token).await {
        Ok(uid) => uid,
        Err(e) => {
            tracing::warn!("ID token rejected: {:?}", e);
            return unauthenticated();
        }
    };

    let mut uow = PgUnitOfWork::new(auth.pool.clone());
    let user = match ensure_user::execute(&mut uow, &firebase_uid).await {
        Ok(user) => user,
        Err(e) => {
            tracing::error!("Failed to resolve user: {:?}", e);
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    // ログイン後の画面が最初に表示するデータに反映するため、GraphQL を実行する前に紐づける
    if let Some(browser_id) = browser_id(req.headers()) {
        if let Err(e) = claim_guest_reviews::execute(&mut uow, user.id(), &browser_id).await {
            tracing::error!("Failed to claim guest reviews: {:?}", e);
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }

    req.extensions_mut().insert(Caller(Some(user)));
    next.run(req).await
}

#[derive(Clone)]
struct Caller(Option<User>);

fn bearer_token(req: &Request) -> Option<&str> {
    let value = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

fn unauthenticated() -> Response {
    let body = serde_json::json!({
        "errors": [{
            "message": "ログインが必要です",
            "extensions": { "code": "UNAUTHENTICATED" }
        }]
    });
    (StatusCode::UNAUTHORIZED, Json(body)).into_response()
}

async fn graphql_handler(
    schema: axum::extract::Extension<AppSchema>,
    axum::extract::Extension(Caller(user)): axum::extract::Extension<Caller>,
    headers: HeaderMap,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let mut request = req.into_inner();
    if user.is_none() && !is_public_request(&mut request) {
        let error = GraphQLError::new("ログインが必要です", "UNAUTHENTICATED").extend();
        return async_graphql::Response::from_errors(vec![
            error.into_server_error(async_graphql::Pos::default())
        ])
        .into();
    }
    if let Some(user) = user {
        request = request.data(user);
    }
    if let Some(browser_id) = browser_id(&headers) {
        request = request.data(browser_id);
    }
    schema.execute(request).await.into()
}

/// 構文エラーの文書は、実行時に同じエラーになるのでここでは通す
fn is_public_request(request: &mut async_graphql::Request) -> bool {
    match request.parsed_query() {
        Ok(document) => is_public_document(document),
        Err(_) => true,
    }
}

pub const BROWSER_ID_HEADER: &str = "x-browser-id";

fn browser_id(headers: &HeaderMap) -> Option<BrowserId> {
    let value = headers.get(BROWSER_ID_HEADER)?.to_str().ok()?;
    uuid::Uuid::parse_str(value.trim()).ok().map(BrowserId)
}

async fn graphql_playground() -> axum::response::Html<String> {
    axum::response::Html(
        async_graphql::http::GraphiQLSource::build()
            .endpoint("/graphql")
            .finish(),
    )
}
