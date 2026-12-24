pub mod constant;
pub mod domain;
pub mod infrastructure;
pub mod ports;
pub mod presentation;
pub mod repository;
pub mod use_case;

use std::sync::Arc;

use async_graphql::ErrorExtensions;
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::extract::{Request, State};
use axum::handler::Handler;
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;

use crate::domain::errors::image_error;
use crate::domain::models::user::User;
use crate::infrastructure::firebase_auth::TokenVerifier;
use crate::presentation::graphql::error::UserFacingError;
use crate::presentation::graphql::{build_schema, AppSchema};
use crate::repository::{PgUnitOfWork, S3ObjectStorage};
use crate::use_case::user::ensure_user;

/// async-graphql-axum は body を直接読むので、axum の `DefaultBodyLimit` は効かない
const MAX_GRAPHQL_BODY_BYTES: usize = 6 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub message: String,
}

pub fn create_app(pool: PgPool, verifier: Arc<TokenVerifier>, storage: S3ObjectStorage) -> Router {
    let schema = build_schema(pool.clone(), storage);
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
                .post(graphql_handler.layer(middleware::from_fn_with_state(auth, authenticate)))
                .layer(RequestBodyLimitLayer::new(MAX_GRAPHQL_BODY_BYTES))
                .layer(middleware::map_response(body_too_large_as_graphql_error)),
        )
        .layer(axum::extract::Extension(schema))
        .layer(cors)
        // async-graphql は、multipart ではないリクエストが Upload の変数にファイルの参照を書くと panic する
        .layer(CatchPanicLayer::new())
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
    match ensure_user::execute(&mut uow, &firebase_uid).await {
        Ok(user) => {
            req.extensions_mut().insert(user);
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

/// `RequestBodyLimitLayer` の 413 は本文が平文なので、画像の容量超過と同じ GraphQL のエラーにする
async fn body_too_large_as_graphql_error(response: Response) -> Response {
    if response.status() != StatusCode::PAYLOAD_TOO_LARGE {
        return response;
    }
    let error = image_error::Error::TooLarge
        .to_user_facing()
        .extend()
        .into_server_error(Default::default());
    let body = async_graphql::Response::from_errors(vec![error]);
    (StatusCode::PAYLOAD_TOO_LARGE, Json(body)).into_response()
}

async fn graphql_handler(
    schema: axum::extract::Extension<AppSchema>,
    axum::extract::Extension(user): axum::extract::Extension<User>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    schema.execute(req.into_inner().data(user)).await.into()
}

async fn graphql_playground() -> axum::response::Html<String> {
    axum::response::Html(
        async_graphql::http::GraphiQLSource::build()
            .endpoint("/graphql")
            .finish(),
    )
}
