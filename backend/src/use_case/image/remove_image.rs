use uuid::Uuid;

use crate::domain::models::image::ImageId;
use crate::domain::models::user::User;
use crate::ports::image_repository::ImageRepository;
use crate::ports::{ObjectStorage, RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

use super::object_key;

pub struct Input {
    pub user: User,
    pub image_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            // 別のリクエストが先に削除した
            RepositoryError::NotFound { .. } => Error::NotFound,
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub async fn execute<U: UnitOfWork, S: ObjectStorage>(
    uow: &mut U,
    storage: &S,
    input: Input,
) -> Result<ImageId, Error> {
    let id = ImageId(input.image_id);
    if uow
        .image_repository()
        .find_by_id(&id, input.user.id())
        .await?
        .is_none()
    {
        return Err(Error::NotFound);
    }

    uow.begin().await?;
    let deleted = delete_row(uow, &id).await;
    rollback_on_error(uow, deleted).await?;
    uow.commit().await?;

    // 行を先に消すので、実体の削除に失敗しても、実体のない画像は取得結果に残らない
    if let Err(error) = storage.delete(&object_key(&id)).await {
        log::warn!("Failed to delete the object of image {}: {:?}", id.0, error);
    }

    Ok(id)
}

/// rollback() の前にリポジトリを drop する
async fn delete_row<U: UnitOfWork>(uow: &mut U, id: &ImageId) -> Result<(), RepositoryError> {
    uow.image_repository().delete(id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::image::{Image, ImageTarget};
    use crate::domain::models::user::UserId;
    use crate::use_case::image::test_support::seed_completed_trial;
    use crate::use_case::test::{test_owner, test_user, FakeObjectStorage, MockUnitOfWork};

    async fn seed_image(uow: &mut MockUnitOfWork, storage: &FakeObjectStorage) -> Image {
        let (trial_id, _) = seed_completed_trial(uow).await;
        let image = Image::new(ImageTarget::Trial(trial_id));
        storage
            .put(&object_key(image.id()), vec![1], "image/jpeg")
            .await
            .unwrap();
        uow.image_repository().insert(&image).await.unwrap();
        image
    }

    async fn exists(uow: &mut MockUnitOfWork, image: &Image) -> bool {
        uow.image_repository()
            .find_by_id(image.id(), &test_owner())
            .await
            .unwrap()
            .is_some()
    }

    fn input(image: &Image) -> Input {
        Input {
            user: test_user(),
            image_id: image.id().0,
        }
    }

    #[tokio::test]
    async fn test_execute_removes_the_row_and_the_object() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let image = seed_image(&mut uow, &storage).await;

        let removed = execute(&mut uow, &storage, input(&image)).await;

        assert_eq!(removed, Ok(image.id().clone()));
        assert!(!exists(&mut uow, &image).await);
        assert!(storage.keys().is_empty());
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_for_missing_or_other_users_image() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let image = seed_image(&mut uow, &storage).await;
        let mut by_other = input(&image);
        by_other.user = User::from_raw(UserId::new());
        let mut missing = input(&image);
        missing.image_id = Uuid::new_v4();

        for input in [by_other, missing] {
            let result = execute(&mut uow, &storage, input).await;
            assert_eq!(result, Err(Error::NotFound));
        }
        assert!(exists(&mut uow, &image).await);
        assert_eq!(storage.keys().len(), 1);
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_execute_keeps_the_object_when_deleting_the_row_fails() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let image = seed_image(&mut uow, &storage).await;
        uow.fail_save();

        let result = execute(&mut uow, &storage, input(&image)).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_success_count(), 1);
        assert_eq!(uow.commit_count(), 0);
        assert!(exists(&mut uow, &image).await);
        assert_eq!(storage.keys().len(), 1);
    }

    #[tokio::test]
    async fn test_execute_succeeds_when_deleting_the_object_fails() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::failing_delete();
        let image = seed_image(&mut uow, &storage).await;

        let result = execute(&mut uow, &storage, input(&image)).await;

        assert_eq!(result, Ok(image.id().clone()));
        assert!(!exists(&mut uow, &image).await);
    }
}
