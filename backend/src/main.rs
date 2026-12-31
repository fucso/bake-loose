use std::net::SocketAddr;

use bake_loose::create_app;
use bake_loose::global::{self, env, EnvLoadError, InitError};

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

    match global::init().await {
        Ok(()) => tracing::info!("Database connection pool created"),
        Err(InitError::Env(e)) => {
            tracing::error!("Failed to load environment: {}", env_load_error_message(&e));
            std::process::exit(1);
        }
        Err(InitError::Database(e)) => {
            tracing::error!("Failed to create database pool: {}", e);
            std::process::exit(1);
        }
        Err(InitError::ObjectStorage(e)) => {
            tracing::error!("Failed to create the object storage client: {}", e);
            std::process::exit(1);
        }
    }

    if env().firebase_auth_emulator && !env().firebase_project_id.starts_with("demo-") {
        tracing::warn!(
            "FIREBASE_AUTH_EMULATOR_HOST is set but the project ID does not start with 'demo-'; unsigned tokens are rejected"
        );
    }
    let app = create_app();

    let addr = SocketAddr::from(([0, 0, 0, 0], env().server_port));
    tracing::info!("Starting server on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
