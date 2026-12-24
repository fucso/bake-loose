use std::time::Duration;

use async_trait::async_trait;
use object_store::aws::AmazonS3;
use object_store::path::Path;
use object_store::signer::Signer;
use object_store::{Attribute, Attributes, ObjectStore, PutOptions, PutPayload};

use crate::infrastructure::object_storage::ObjectStorageClients;
use crate::ports::error::RepositoryError;
use crate::ports::object_storage::{ObjectKey, ObjectStorage};

pub struct S3ObjectStorage {
    internal: AmazonS3,
    public: AmazonS3,
}

impl S3ObjectStorage {
    pub fn new(clients: ObjectStorageClients) -> Self {
        Self {
            internal: clients.internal,
            public: clients.public,
        }
    }
}

fn path(key: &ObjectKey) -> Path {
    Path::from(key.as_str())
}

fn to_repository_error(error: object_store::Error) -> RepositoryError {
    RepositoryError::Internal {
        message: error.to_string(),
    }
}

#[async_trait]
impl ObjectStorage for S3ObjectStorage {
    async fn put(
        &self,
        key: &ObjectKey,
        body: Vec<u8>,
        content_type: &str,
    ) -> Result<(), RepositoryError> {
        let options = PutOptions {
            attributes: Attributes::from_iter([(Attribute::ContentType, content_type.to_string())]),
            ..PutOptions::default()
        };
        self.internal
            .put_opts(&path(key), PutPayload::from(body), options)
            .await
            .map(|_| ())
            .map_err(to_repository_error)
    }

    async fn presigned_get_url(
        &self,
        key: &ObjectKey,
        expires_in: Duration,
    ) -> Result<String, RepositoryError> {
        self.public
            .signed_url(reqwest::Method::GET, &path(key), expires_in)
            .await
            .map(String::from)
            .map_err(to_repository_error)
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), RepositoryError> {
        match self.internal.delete(&path(key)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(to_repository_error(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::object_storage::{connect, ObjectStorageConfig};

    fn storage() -> S3ObjectStorage {
        let config = ObjectStorageConfig {
            endpoint: "http://rustfs:9000".to_string(),
            public_endpoint: "http://localhost:9000".to_string(),
            bucket: "images".to_string(),
            region: "us-east-1".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
        };
        S3ObjectStorage::new(connect(&config).unwrap())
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
