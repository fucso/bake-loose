use std::sync::Arc;
use tokio::sync::Mutex;

use crate::domain::models::image::{Image, ImageId, ImageTarget};
use crate::domain::models::project::Project;
use crate::domain::models::trial::Trial;
use crate::domain::models::user::UserId;
use crate::ports::image_repository::ImageRepository;
use crate::ports::RepositoryError;

use super::mock_unit_of_work::{owned_by, save_failure, SaveFailure, TxHandle};

#[derive(Clone)]
pub struct MockImageRepository {
    pub(super) images: Arc<Mutex<Vec<Image>>>,
    pub(super) trials: Arc<Mutex<Vec<Trial>>>,
    pub(super) projects: Arc<Mutex<Vec<Project>>>,
    pub(super) save_failure: SaveFailure,
    pub(super) tx_handle: Option<TxHandle>,
}

impl MockImageRepository {
    async fn owns(&self, target: &ImageTarget, owner_id: &UserId) -> bool {
        let projects = self.projects.lock().await;
        let trials = self.trials.lock().await;
        trials
            .iter()
            .find(|t| t.id() == target.trial_id())
            .filter(|t| owned_by(&projects, t.project_id(), owner_id))
            .is_some_and(|t| target.step_id().is_none_or(|id| t.step(id).is_some()))
    }
}

#[async_trait::async_trait]
impl ImageRepository for MockImageRepository {
    async fn count_locking_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Option<usize>, RepositoryError> {
        // 本番の行ロックは、トランザクションの外では文の終了とともに外れる
        if self.tx_handle.is_none() {
            return Err(RepositoryError::Internal {
                message: "count_locking_target must run in a transaction".to_string(),
            });
        }
        if !self.owns(target, owner_id).await {
            return Ok(None);
        }
        let images = self.images.lock().await;
        Ok(Some(images.iter().filter(|i| i.target() == target).count()))
    }

    async fn insert(&self, image: &Image) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        self.images.lock().await.push(image.clone());
        Ok(())
    }

    async fn find_by_target(
        &self,
        target: &ImageTarget,
        owner_id: &UserId,
    ) -> Result<Vec<Image>, RepositoryError> {
        if !self.owns(target, owner_id).await {
            return Ok(Vec::new());
        }
        let images = self.images.lock().await;
        Ok(images
            .iter()
            .filter(|i| i.target() == target)
            .cloned()
            .collect())
    }

    async fn find_by_id(
        &self,
        id: &ImageId,
        owner_id: &UserId,
    ) -> Result<Option<Image>, RepositoryError> {
        let image = self
            .images
            .lock()
            .await
            .iter()
            .find(|i| i.id() == id)
            .cloned();
        match image {
            Some(image) if self.owns(image.target(), owner_id).await => Ok(Some(image)),
            _ => Ok(None),
        }
    }

    async fn delete(&self, id: &ImageId) -> Result<(), RepositoryError> {
        if let Some(error) = save_failure(&self.save_failure) {
            return Err(error);
        }
        let mut images = self.images.lock().await;
        let index =
            images
                .iter()
                .position(|i| i.id() == id)
                .ok_or_else(|| RepositoryError::NotFound {
                    entity: "image".to_string(),
                    id: id.0.to_string(),
                })?;
        images.remove(index);
        Ok(())
    }
}
