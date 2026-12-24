use std::sync::OnceLock;

use crate::infrastructure::object_storage::ObjectStorageConfig;

#[derive(Debug, Clone)]
pub struct Env {
    pub database_url: String,

    pub server_port: u16,

    pub firebase_project_id: String,

    pub firebase_auth_emulator: bool,

    pub object_storage: ObjectStorageConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    MissingEnv { name: &'static str },
    InvalidValue { name: &'static str },
}

static ENV: OnceLock<Env> = OnceLock::new();

pub fn get() -> &'static Env {
    ENV.get()
        .expect("Env is not initialized. Call constant::env::load() first.")
}

pub fn load() -> Result<(), LoadError> {
    if ENV.get().is_some() {
        return Ok(());
    }

    let database_url = std::env::var("DATABASE_URL").map_err(|_| LoadError::MissingEnv {
        name: "DATABASE_URL",
    })?;

    let server_port = match std::env::var("SERVER_PORT") {
        Ok(port_str) => port_str
            .parse::<u16>()
            .map_err(|_| LoadError::InvalidValue {
                name: "SERVER_PORT",
            })?,
        Err(_) => 8080,
    };

    let firebase_project_id =
        std::env::var("FIREBASE_PROJECT_ID").map_err(|_| LoadError::MissingEnv {
            name: "FIREBASE_PROJECT_ID",
        })?;
    if firebase_project_id.is_empty() {
        return Err(LoadError::InvalidValue {
            name: "FIREBASE_PROJECT_ID",
        });
    }

    let firebase_auth_emulator =
        std::env::var("FIREBASE_AUTH_EMULATOR_HOST").is_ok_and(|host| !host.is_empty());

    let object_storage = load_object_storage()?;

    let env = Env {
        database_url,
        server_port,
        firebase_project_id,
        firebase_auth_emulator,
        object_storage,
    };

    // 競合する可能性があるので、エラーは無視（別スレッドで初期化済み）
    let _ = ENV.set(env);

    Ok(())
}

/// S3 互換ストレージの設定。リージョンを使わないサービス（R2 など）も `us-east-1` を受け付ける
pub fn load_object_storage() -> Result<ObjectStorageConfig, LoadError> {
    Ok(ObjectStorageConfig {
        endpoint: required("S3_ENDPOINT")?,
        public_endpoint: required("S3_PUBLIC_ENDPOINT")?,
        bucket: required("S3_BUCKET")?,
        region: std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
        access_key_id: required("S3_ACCESS_KEY_ID")?,
        secret_access_key: required("S3_SECRET_ACCESS_KEY")?,
    })
}

fn required(name: &'static str) -> Result<String, LoadError> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value),
        Ok(_) => Err(LoadError::InvalidValue { name }),
        Err(_) => Err(LoadError::MissingEnv { name }),
    }
}
