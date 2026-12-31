pub mod env;
mod resources;

pub use env::{get as env, load as load_env, Env, LoadError as EnvLoadError};
pub use resources::{image_storage, pool, scope, token_verifier, Resources};

use std::sync::Arc;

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
    load_env().map_err(InitError::Env)?;
    let pool = database::create_pool(&env().database_url)
        .await
        .map_err(InitError::Database)?;
    let token_verifier = Arc::new(TokenVerifier::new(
        env().firebase_project_id.clone(),
        env().firebase_auth_emulator,
    ));
    let image_storage = Arc::new(
        S3ObjectStorage::connect(&env().object_storage).map_err(InitError::ObjectStorage)?,
    );
    resources::set(Resources {
        pool,
        token_verifier,
        image_storage,
    });
    Ok(())
}
