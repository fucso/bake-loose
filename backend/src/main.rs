//! bake-loose バックエンド エントリーポイント
//!
//! サーバーの起動処理を行う。

use std::net::SocketAddr;
use std::sync::Arc;

use bake_loose::constant::{env, load_env, EnvLoadError};
use bake_loose::create_app;
use bake_loose::infrastructure::database;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;

fn env_load_error_message(e: &EnvLoadError) -> String {
    match e {
        EnvLoadError::MissingEnv { name } => {
            format!("Required environment variable '{}' is not set", name)
        }
        EnvLoadError::InvalidValue { name } => {
            format!("Invalid value for environment variable '{}'", name)
        }
    }
}

#[tokio::main]
async fn main() {
    // ロギングの初期化
    tracing_subscriber::fmt::init();

    // 環境変数の読み込み
    if let Err(e) = load_env() {
        tracing::error!("Failed to load environment: {}", env_load_error_message(&e));
        std::process::exit(1);
    }

    // DB接続プールの作成
    let pool = match database::create_pool(&env().database_url).await {
        Ok(pool) => {
            tracing::info!("Database connection pool created");
            pool
        }
        Err(e) => {
            tracing::error!("Failed to create database pool: {}", e);
            std::process::exit(1);
        }
    };

    // アプリケーションの構築
    let verifier = Arc::new(TokenVerifier::new(
        env().firebase_project_id.clone(),
        env().firebase_auth_emulator,
    ));
    if env().firebase_auth_emulator && !env().firebase_project_id.starts_with("demo-") {
        tracing::warn!(
            "FIREBASE_AUTH_EMULATOR_HOST is set but the project ID does not start with 'demo-'; unsigned tokens are rejected"
        );
    }
    let app = create_app(pool, verifier);

    // サーバー起動
    let addr = SocketAddr::from(([0, 0, 0, 0], env().server_port));
    tracing::info!("Starting server on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
