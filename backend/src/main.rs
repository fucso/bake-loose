use std::net::SocketAddr;

use bake_loose::global::{self, env};
use bake_loose::{create_app, AppConfig};
use tokio::signal::unix::{signal, SignalKind};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    if global::init().await.is_err() {
        tracing::error!("Initialization failed; shutting down");
        std::process::exit(1);
    }

    let config = AppConfig {
        cors_allowed_origins: env().cors_allowed_origins.clone(),
        graphiql_enabled: env().graphiql_enabled,
    };
    let app = create_app(config);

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
    global::pool().close().await;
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
