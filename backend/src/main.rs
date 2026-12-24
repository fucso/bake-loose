use std::net::SocketAddr;
use std::sync::Arc;

use bake_loose::constant::{env, load_env, EnvLoadError};
use bake_loose::infrastructure::database;
use bake_loose::infrastructure::firebase_auth::TokenVerifier;
use bake_loose::{create_app, AppConfig};
use tokio::signal::unix::{signal, SignalKind};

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
    tracing_subscriber::fmt::init();

    if let Err(e) = load_env() {
        tracing::error!("Failed to load environment: {}", env_load_error_message(&e));
        std::process::exit(1);
    }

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

    let verifier = Arc::new(TokenVerifier::new(
        env().firebase_project_id.clone(),
        env().firebase_auth_emulator,
    ));
    if env().firebase_auth_emulator && !env().firebase_project_id.starts_with("demo-") {
        tracing::warn!(
            "FIREBASE_AUTH_EMULATOR_HOST is set but the project ID does not start with 'demo-'; unsigned tokens are rejected"
        );
    }
    let config = AppConfig {
        cors_allowed_origins: env().cors_allowed_origins.clone(),
        graphiql_enabled: env().graphiql_enabled,
    };
    let app = create_app(pool.clone(), verifier, config);

    let addr = SocketAddr::from(([0, 0, 0, 0], env().server_port));
    tracing::info!("Starting server on {}", addr);

    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(e) => {
            tracing::error!("Failed to bind {}: {}", addr, e);
            std::process::exit(1);
        }
    };
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!("Server error: {}", e);
        std::process::exit(1);
    }
    pool.close().await;
}

async fn shutdown_signal() {
    let mut terminate = match signal(SignalKind::terminate()) {
        Ok(terminate) => terminate,
        Err(e) => {
            tracing::error!("Failed to install SIGTERM handler: {}", e);
            std::process::exit(1);
        }
    };
    tokio::select! {
        _ = terminate.recv() => tracing::info!("SIGTERM received, shutting down"),
        Ok(()) = tokio::signal::ctrl_c() => tracing::info!("Ctrl-C received, shutting down"),
    }
}
