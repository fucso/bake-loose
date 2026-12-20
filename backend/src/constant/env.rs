use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct Env {
    pub database_url: String,

    pub server_port: u16,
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

    let env = Env {
        database_url,
        server_port,
    };

    // 競合する可能性があるので、エラーは無視（別スレッドで初期化済み）
    let _ = ENV.set(env);

    Ok(())
}
