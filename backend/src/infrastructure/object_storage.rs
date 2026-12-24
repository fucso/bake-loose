//! S3 互換 API のクライアント。サービス固有の API は使わない。

use object_store::aws::{AmazonS3, AmazonS3Builder};

#[derive(Debug, Clone)]
pub struct ObjectStorageConfig {
    /// backend からつなぐ接続先（例: `http://rustfs:9000`）
    pub endpoint: String,
    /// ブラウザからつなぐ接続先。期限付き URL の署名にはホスト名が含まれるため、backend 用と分ける
    pub public_endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

/// 保存・削除に使うクライアントと、期限付き URL の署名に使うクライアント
pub struct ObjectStorageClients {
    pub api: AmazonS3,
    pub browser: AmazonS3,
}

pub fn connect(config: &ObjectStorageConfig) -> Result<ObjectStorageClients, object_store::Error> {
    let build = |endpoint: &str| {
        // バケット名をパスに入れる形（path style）は、S3 互換のサービスが広く受け付ける
        AmazonS3Builder::new()
            .with_endpoint(endpoint)
            .with_virtual_hosted_style_request(false)
            .with_allow_http(true)
            .with_bucket_name(&config.bucket)
            .with_region(&config.region)
            .with_access_key_id(&config.access_key_id)
            .with_secret_access_key(&config.secret_access_key)
            .build()
    };
    Ok(ObjectStorageClients {
        api: build(&config.endpoint)?,
        browser: build(&config.public_endpoint)?,
    })
}
