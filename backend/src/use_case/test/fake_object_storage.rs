use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use crate::ports::{ObjectKey, ObjectStorage, RepositoryError};

#[derive(Default)]
pub struct FakeObjectStorage {
    objects: Mutex<BTreeMap<String, Vec<u8>>>,
    fail_put: bool,
    fail_delete: bool,
}

impl FakeObjectStorage {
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

    pub fn keys(&self) -> Vec<String> {
        self.objects.lock().unwrap().keys().cloned().collect()
    }
}

fn failure() -> RepositoryError {
    RepositoryError::Internal {
        message: "storage failed (fake)".to_string(),
    }
}

#[async_trait::async_trait]
impl ObjectStorage for FakeObjectStorage {
    async fn put(
        &self,
        key: &ObjectKey,
        body: Vec<u8>,
        _content_type: &str,
    ) -> Result<(), RepositoryError> {
        if self.fail_put {
            return Err(failure());
        }
        self.objects
            .lock()
            .unwrap()
            .insert(key.as_str().to_string(), body);
        Ok(())
    }

    async fn presigned_get_url(
        &self,
        key: &ObjectKey,
        expires_in: Duration,
    ) -> Result<String, RepositoryError> {
        Ok(format!(
            "fake://{}?expires={}",
            key.as_str(),
            expires_in.as_secs()
        ))
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), RepositoryError> {
        if self.fail_delete {
            return Err(failure());
        }
        self.objects.lock().unwrap().remove(key.as_str());
        Ok(())
    }
}
