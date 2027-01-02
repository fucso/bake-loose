pub mod env;
mod resources;

pub use env::{get as env, load as load_env, Env, LoadError as EnvLoadError};
pub use resources::{object_storage, pool, scope, token_verifier, Resources};

use std::sync::Arc;

use sqlx::PgPool;

use crate::infrastructure::database;
use crate::infrastructure::firebase_auth::TokenVerifier;
use crate::infrastructure::object_storage::{ObjectStorageError, S3ObjectStorage};

#[derive(Debug)]
pub enum InitError {
    Env(EnvLoadError),
    Database(sqlx::Error),
    ObjectStorage(ObjectStorageError),
}

pub async fn init() -> Result<(), InitError> {
    init_env()?;
    let pool = build_pool().await?;
    let token_verifier = build_token_verifier();
    let object_storage = build_object_storage()?;
    resources::set(Resources {
        pool,
        token_verifier,
        object_storage,
    });
    Ok(())
}

fn init_env() -> Result<(), InitError> {
    load_env().map_err(|e| {
        match &e {
            EnvLoadError::MissingEnv { name } => {
                tracing::error!("Required environment variable '{}' is not set", name)
            }
            EnvLoadError::InvalidValue { name } => {
                tracing::error!("Invalid value for environment variable '{}'", name)
            }
        }
        InitError::Env(e)
    })?;
    tracing::info!("Environment variables loaded");
    Ok(())
}

async fn build_pool() -> Result<PgPool, InitError> {
    let pool = database::create_pool(&env().database_url)
        .await
        .map_err(|e| {
            tracing::error!("Failed to create database pool: {}", e);
            InitError::Database(e)
        })?;
    tracing::info!("Database connection pool created");
    Ok(pool)
}

fn build_token_verifier() -> Arc<TokenVerifier> {
    let env = env();
    if env.firebase_auth_emulator && !env.firebase_project_id.starts_with("demo-") {
        tracing::warn!(
            "FIREBASE_AUTH_EMULATOR_HOST is set but the project ID does not start with 'demo-'; unsigned tokens are rejected"
        );
    }
    let token_verifier = Arc::new(TokenVerifier::new(
        env.firebase_project_id.clone(),
        env.firebase_auth_emulator,
    ));
    tracing::info!("Firebase token verifier created");
    token_verifier
}

fn build_object_storage() -> Result<Arc<S3ObjectStorage>, InitError> {
    let object_storage = S3ObjectStorage::connect(&env().object_storage).map_err(|e| {
        tracing::error!("Failed to create the object storage client: {}", e);
        InitError::ObjectStorage(e)
    })?;
    tracing::info!("Object storage client created");
    Ok(Arc::new(object_storage))
}
