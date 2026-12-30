use crate::domain::models::image::ImageId;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait ImageStorage: Send + Sync {
    async fn put(&self, id: &ImageId, bytes: Vec<u8>) -> Result<(), RepositoryError>;

    async fn url(&self, id: &ImageId) -> Result<String, RepositoryError>;

    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError>;
}
