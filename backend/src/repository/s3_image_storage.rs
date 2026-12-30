use std::time::Duration;

use async_trait::async_trait;

use crate::domain::models::image::ImageId;
use crate::infrastructure::object_storage::{ObjectKey, ObjectStorageError, S3ObjectStorage};
use crate::ports::error::RepositoryError;
use crate::ports::ImageStorage;

const CONTENT_TYPE: &str = "image/jpeg";
const URL_LIFETIME: Duration = Duration::from_secs(60 * 60);

pub struct S3ImageStorage {
    storage: S3ObjectStorage,
}

impl S3ImageStorage {
    pub fn new(storage: S3ObjectStorage) -> Self {
        Self { storage }
    }
}

fn key(id: &ImageId) -> ObjectKey {
    ObjectKey::new(format!("images/{}.jpg", id.0))
}

fn to_repository_error(error: ObjectStorageError) -> RepositoryError {
    RepositoryError::Internal {
        message: error.to_string(),
    }
}

#[async_trait]
impl ImageStorage for S3ImageStorage {
    async fn put(&self, id: &ImageId, bytes: Vec<u8>) -> Result<(), RepositoryError> {
        self.storage
            .put(&key(id), bytes, CONTENT_TYPE)
            .await
            .map_err(to_repository_error)
    }

    async fn url(&self, id: &ImageId) -> Result<String, RepositoryError> {
        self.storage
            .presigned_get_url(&key(id), URL_LIFETIME)
            .await
            .map_err(to_repository_error)
    }

    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError> {
        self.storage
            .delete(&key(id))
            .await
            .map_err(to_repository_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::object_storage::ObjectStorageConfig;

    #[tokio::test]
    async fn url_points_to_the_jpeg_of_the_image_and_lasts_an_hour() {
        let config = ObjectStorageConfig {
            endpoint: "http://rustfs:9000".to_string(),
            public_endpoint: "http://localhost:9000".to_string(),
            bucket: "images".to_string(),
            region: "us-east-1".to_string(),
            access_key_id: "access".to_string(),
            secret_access_key: "secret".to_string(),
        };
        let storage = S3ImageStorage::new(S3ObjectStorage::connect(&config).unwrap());
        let id = ImageId::new();

        let url = storage.url(&id).await.unwrap();

        assert!(
            url.starts_with(&format!(
                "http://localhost:9000/images/images/{}.jpg?",
                id.0
            )),
            "{url}"
        );
        assert!(url.contains("X-Amz-Expires=3600"), "{url}");
    }
}
