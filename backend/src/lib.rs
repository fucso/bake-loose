pub mod domain;
pub mod global;
pub mod infrastructure;
pub mod ports;
pub mod presentation;
pub mod repository;
#[cfg(feature = "testing")]
pub mod testing;
pub mod use_case;

use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::extract::Request;
use axum::handler::Handler;
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};

use crate::domain::models::accessor::{Accessor, BrowserId};
use crate::presentation::graphql::{build_schema, AppSchema};
use crate::repository::PgUnitOfWork;
use crate::use_case::user::ensure_user;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub message: String,
}

pub fn create_app() -> Router {
    let schema = build_schema();

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health_check))
        .route("/", get(health_check))
        .route(
            "/graphql",
            get(graphql_playground).post(graphql_handler.layer(middleware::from_fn(authenticate))),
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

async fn authenticate(mut req: Request, next: Next) -> Response {
    let browser_id = browser_id(req.headers());
    if !req.headers().contains_key(header::AUTHORIZATION) {
        req.extensions_mut().insert(Accessor::guest(browser_id));
        return next.run(req).await;
    }
    let Some(token) = bearer_token(&req) else {
        return unauthenticated();
    };
    let firebase_uid = match global::token_verifier().verify(token).await {
        Ok(uid) => uid,
        Err(e) => {
            tracing::warn!("ID token rejected: {:?}", e);
            return unauthenticated();
        }
    };

    let mut uow = PgUnitOfWork::new(global::pool());
    match ensure_user::execute(&mut uow, &firebase_uid).await {
        Ok(user) => {
            req.extensions_mut()
                .insert(Accessor::logged_in(user, browser_id));
            next.run(req).await
        }
        Err(e) => {
            tracing::error!("Failed to resolve user: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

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
    axum::extract::Extension(accessor): axum::extract::Extension<Accessor>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    schema.execute(req.into_inner().data(accessor)).await.into()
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
