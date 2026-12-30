use std::collections::HashSet;
use std::sync::Mutex;

use crate::domain::models::image::ImageId;
use crate::ports::{ImageStorage, RepositoryError};

#[derive(Default)]
pub struct FakeImageStorage {
    stored: Mutex<HashSet<ImageId>>,
    fail_put: bool,
    fail_delete: bool,
}

impl FakeImageStorage {
    pub fn failing_put() -> Self {
        Self {
            fail_put: true,
            ..Self::default()
        }
    }

    pub fn failing_delete() -> Self {
        Self {
            fail_delete: true,
            ..Self::default()
        }
    }

    pub fn stored(&self) -> Vec<ImageId> {
        self.stored.lock().unwrap().iter().cloned().collect()
    }

    pub fn url_of(id: &ImageId) -> String {
        format!("fake://{}", id.0)
    }
}

fn failure() -> RepositoryError {
    RepositoryError::Internal {
        message: "storage failed (fake)".to_string(),
    }
}

#[async_trait::async_trait]
impl ImageStorage for FakeImageStorage {
    async fn put(&self, id: &ImageId, _bytes: Vec<u8>) -> Result<(), RepositoryError> {
        if self.fail_put {
            return Err(failure());
        }
        self.stored.lock().unwrap().insert(id.clone());
        Ok(())
    }

    async fn url(&self, id: &ImageId) -> Result<String, RepositoryError> {
        Ok(Self::url_of(id))
    }

    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError> {
        if self.fail_delete {
            return Err(failure());
        }
        self.stored.lock().unwrap().remove(id);
        Ok(())
    }
}
