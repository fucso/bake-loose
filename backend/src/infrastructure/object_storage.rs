use std::time::Duration;

use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path;
use object_store::signer::Signer;
use object_store::{Attribute, Attributes, ObjectStore, PutOptions, PutPayload};

#[derive(Debug, Clone)]
pub struct ObjectStorageConfig {
    pub endpoint: String,
    /// ブラウザからつなぐ接続先。期限付き URL の署名にはホスト名が含まれるため、backend 用と分ける
    pub public_endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ObjectStorageError(#[from] object_store::Error);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectKey(String);

impl ObjectKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn path(&self) -> Path {
        Path::from(self.0.as_str())
    }
}

pub struct S3ObjectStorage {
    internal: AmazonS3,
    public: AmazonS3,
}

impl S3ObjectStorage {
    pub fn connect(config: &ObjectStorageConfig) -> Result<Self, ObjectStorageError> {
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
        Ok(Self {
            internal: build(&config.endpoint)?,
            public: build(&config.public_endpoint)?,
        })
    }

    /// 同じキーのオブジェクトがあれば置き換える
    pub async fn put(
        &self,
        key: &ObjectKey,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), ObjectStorageError> {
        let options = PutOptions {
            attributes: Attributes::from_iter([(Attribute::ContentType, content_type.to_string())]),
            ..PutOptions::default()
        };
        self.internal
            .put_opts(&key.path(), PutPayload::from(body), options)
            .await?;
        Ok(())
    }

    /// ブラウザが `expires_in` のあいだだけ直接読める URL
    pub async fn presigned_get_url(
        &self,
        key: &ObjectKey,
        expires_in: Duration,
    ) -> Result<String, ObjectStorageError> {
        let url = self
            .public
            .signed_url(reqwest::Method::GET, &key.path(), expires_in)
            .await?;
        Ok(url.into())
    }

    /// オブジェクトが無くても成功する
    pub async fn delete(&self, key: &ObjectKey) -> Result<(), ObjectStorageError> {
        // S3 の DeleteObject は、キーが無くても成功を返す。404 はバケットが無いときだけ返る
        self.internal.delete(&key.path()).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage() -> S3ObjectStorage {
        let config = ObjectStorageConfig {
            endpoint: "http://rustfs:9000".to_string(),
            public_endpoint: "http://localhost:9000".to_string(),
            bucket: "images".to_string(),
            region: "us-east-1".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
        };
        S3ObjectStorage::connect(&config).unwrap()
    }

    #[tokio::test]
    async fn presigned_url_points_to_the_browser_endpoint() {
        let url = storage()
            .presigned_get_url(&ObjectKey::new("a/b.png"), Duration::from_secs(60))
            .await
            .unwrap();

        assert!(
            url.starts_with("http://localhost:9000/images/a/b.png?"),
            "{url}"
        );
        assert!(url.contains("X-Amz-Expires=60"), "{url}");
    }
}
