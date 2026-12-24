use crate::domain::models::image::ImageTarget;
use crate::domain::models::user::User;
use crate::ports::image_repository::ImageRepository;
use crate::ports::{ObjectStorage, RepositoryError, UnitOfWork};

use super::{with_url, ImageWithUrl};

pub struct Input {
    pub user: User,
    pub target: ImageTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        Error::Infrastructure(format!("{:?}", error))
    }
}

/// 追加した順に返す
pub async fn execute<U: UnitOfWork, S: ObjectStorage>(
    uow: &mut U,
    storage: &S,
    input: Input,
) -> Result<Vec<ImageWithUrl>, Error> {
    let images = uow
        .image_repository()
        .find_by_target(&input.target, input.user.id())
        .await?;

    let mut listed = Vec::with_capacity(images.len());
    for image in images {
        listed.push(with_url(storage, image).await?);
    }
    Ok(listed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::image::Image;
    use crate::domain::models::user::UserId;
    use crate::use_case::image::test_support::seed_completed_trial;
    use crate::use_case::test::{test_user, FakeObjectStorage, MockUnitOfWork};

    #[tokio::test]
    async fn test_execute_returns_images_of_the_target_in_order_only_to_the_owner() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let (trial_id, step_id) = seed_completed_trial(&mut uow).await;
        let target = ImageTarget::Trial(trial_id.clone());
        let first = Image::new(target.clone());
        let second = Image::new(target.clone());
        let on_step = Image::new(ImageTarget::Step(trial_id, step_id));
        for image in [&first, &on_step, &second] {
            uow.image_repository().insert(image).await.unwrap();
        }

        let input = |user| Input {
            user,
            target: target.clone(),
        };
        let listed = execute(&mut uow, &storage, input(test_user()))
            .await
            .unwrap();
        let listed_by_other = execute(&mut uow, &storage, input(User::from_raw(UserId::new())))
            .await
            .unwrap();

        let images: Vec<&Image> = listed.iter().map(|l| &l.image).collect();
        assert_eq!(images, vec![&first, &second]);
        assert_eq!(
            listed[0].url,
            format!("fake://images/{}.jpg?expires=3600", first.id().0)
        );
        assert!(listed_by_other.is_empty());
    }
}
