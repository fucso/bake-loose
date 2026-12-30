//! サーバーのライフサイクルで持つもの

pub mod env;
mod resources;

pub use env::{get as env, load as load_env, Env, LoadError as EnvLoadError};
pub use resources::{pool, scope, token_verifier, Resources};

use std::sync::Arc;

use crate::infrastructure::database;
use crate::infrastructure::firebase_auth::TokenVerifier;

#[derive(Debug)]
pub enum InitError {
    Env(EnvLoadError),
    Database(sqlx::Error),
}

/// 環境変数を読み込み、DB の接続プールとトークン検証器を作る
pub async fn init() -> Result<(), InitError> {
    load_env().map_err(InitError::Env)?;
    let pool = database::create_pool(&env().database_url)
        .await
        .map_err(InitError::Database)?;
    let token_verifier = Arc::new(TokenVerifier::new(
        env().firebase_project_id.clone(),
        env().firebase_auth_emulator,
    ));
    resources::set(Resources {
        pool,
        token_verifier,
    });
    Ok(())
}
