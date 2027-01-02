use std::net::SocketAddr;

use bake_loose::create_app;
use bake_loose::global::{self, env};
use bake_loose::infrastructure::object_storage::S3ObjectStorage;
use bake_loose::repository::S3ImageStorage;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    if global::init().await.is_err() {
        tracing::error!("Initialization failed; shutting down");
        std::process::exit(1);
    }

    let storage = match S3ObjectStorage::connect(&env().object_storage) {
        Ok(storage) => S3ImageStorage::new(storage),
        Err(e) => {
            tracing::error!("Failed to create the object storage client: {}", e);
            std::process::exit(1);
        }
    };

    let app = create_app(storage);

    let addr = SocketAddr::from(([0, 0, 0, 0], env().server_port));
    tracing::info!("Starting server on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
