use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::PgPool;

pub async fn create_pool(url: &str) -> Result<PgPool, sqlx::Error> {
    let options: PgConnectOptions = url.parse()?;
    // sqlx の require は暗号化するだけで、証明書を検証しない
    if matches!(options.get_ssl_mode(), PgSslMode::Require) {
        return Err(sqlx::Error::Configuration(
            "sslmode=require does not verify the server certificate; use sslmode=verify-full"
                .into(),
        ));
    }
    PgPoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rejects_sslmode_require() {
        let result = create_pool("postgres://user:pass@localhost:1/db?sslmode=require").await;

        assert!(matches!(result, Err(sqlx::Error::Configuration(_))));
    }
}
