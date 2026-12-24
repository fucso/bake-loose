use std::sync::OnceLock;

use axum::http::HeaderValue;

#[derive(Debug, Clone)]
pub struct Env {
    pub database_url: String,

    pub server_port: u16,

    pub firebase_project_id: String,

    pub firebase_auth_emulator: bool,

    pub cors_allowed_origins: Vec<HeaderValue>,

    pub graphiql_enabled: bool,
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

    let cors_allowed_origins =
        parse_cors_allowed_origins(&std::env::var("CORS_ALLOWED_ORIGINS").unwrap_or_default())?;

    let graphiql_enabled = parse_flag(
        "GRAPHIQL_ENABLED",
        &std::env::var("GRAPHIQL_ENABLED").unwrap_or_default(),
    )?;

    let env = Env {
        database_url,
        server_port,
        firebase_project_id,
        firebase_auth_emulator,
        cors_allowed_origins,
        graphiql_enabled,
    };

    // 競合する可能性があるので、エラーは無視（別スレッドで初期化済み）
    let _ = ENV.set(env);

    Ok(())
}

fn parse_cors_allowed_origins(value: &str) -> Result<Vec<HeaderValue>, LoadError> {
    let invalid = || LoadError::InvalidValue {
        name: "CORS_ALLOWED_ORIGINS",
    };
    value
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(|origin| {
            let has_scheme = origin.starts_with("http://") || origin.starts_with("https://");
            if !has_scheme || origin.ends_with('/') {
                return Err(invalid());
            }
            HeaderValue::from_str(origin).map_err(|_| invalid())
        })
        .collect()
}

fn parse_flag(name: &'static str, value: &str) -> Result<bool, LoadError> {
    match value {
        "" | "false" => Ok(false),
        "true" => Ok(true),
        _ => Err(LoadError::InvalidValue { name }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cors_allowed_origins_splits_and_trims() {
        assert_eq!(
            parse_cors_allowed_origins(" http://localhost:3000 ,, https://example.com,"),
            Ok(vec![
                HeaderValue::from_static("http://localhost:3000"),
                HeaderValue::from_static("https://example.com"),
            ])
        );
    }

    #[test]
    fn test_parse_cors_allowed_origins_empty_allows_nobody() {
        for value in ["", "  ", ","] {
            assert_eq!(parse_cors_allowed_origins(value), Ok(vec![]), "{value:?}");
        }
    }

    #[test]
    fn test_parse_cors_allowed_origins_rejects_invalid_origin() {
        for value in [
            "*",
            "example.com",
            "ftp://example.com",
            "https://example.com/",
            "https://exam\nple.com",
            "https://example.com,*",
        ] {
            assert_eq!(
                parse_cors_allowed_origins(value),
                Err(LoadError::InvalidValue {
                    name: "CORS_ALLOWED_ORIGINS"
                }),
                "{value:?}"
            );
        }
    }

    #[test]
    fn test_parse_flag() {
        assert_eq!(parse_flag("FLAG", ""), Ok(false));
        assert_eq!(parse_flag("FLAG", "false"), Ok(false));
        assert_eq!(parse_flag("FLAG", "true"), Ok(true));
        for value in ["1", "TRUE", " true"] {
            assert_eq!(
                parse_flag("FLAG", value),
                Err(LoadError::InvalidValue { name: "FLAG" }),
                "{value:?}"
            );
        }
    }
}
