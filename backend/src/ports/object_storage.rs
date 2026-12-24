use std::time::Duration;

use crate::ports::error::RepositoryError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectKey(String);

impl ObjectKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[async_trait::async_trait]
pub trait ObjectStorage: Send + Sync {
    /// 同じキーのオブジェクトがあれば置き換える
    async fn put(
        &self,
        key: &ObjectKey,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), RepositoryError>;

    /// ブラウザが `expires_in` のあいだだけ直接読める URL
    async fn presigned_get_url(
        &self,
        key: &ObjectKey,
        expires_in: Duration,
    ) -> Result<String, RepositoryError>;

    /// オブジェクトが無くても成功する
    async fn delete(&self, key: &ObjectKey) -> Result<(), RepositoryError>;
}
