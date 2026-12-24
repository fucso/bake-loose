use uuid::Uuid;

use crate::domain::actions::image::add_image;
use crate::domain::models::image::ImageTarget;
use crate::domain::models::step::StepId;
use crate::domain::models::trial::TrialId;
use crate::domain::models::user::User;
use crate::ports::image_repository::ImageRepository;
use crate::ports::{ObjectStorage, RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

use super::{object_key, with_url, ImageWithUrl};

const CONTENT_TYPE: &str = "image/jpeg";

pub struct Input {
    pub user: User,
    pub trial_id: Uuid,
    /// `None` なら Trial 本体の画像
    pub step_id: Option<Uuid>,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TrialNotFound,
    StepNotFound,
    Domain(add_image::Error),
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        Error::Infrastructure(format!("{:?}", error))
    }
}

pub async fn execute<U: UnitOfWork, S: ObjectStorage>(
    uow: &mut U,
    storage: &S,
    input: Input,
) -> Result<ImageWithUrl, Error> {
    // 中身の拒否は対象の有無に依らないので、DB に触る前に返す
    add_image::validate_content(&input.bytes).map_err(Error::Domain)?;

    let trial_id = TrialId(input.trial_id);
    let target = match input.step_id {
        Some(step_id) => ImageTarget::Step(trial_id, StepId(step_id)),
        None => ImageTarget::Trial(trial_id),
    };

    uow.begin().await?;
    let added = add_to_locked_target(uow, storage, target, &input.user, input.bytes).await;
    let image = rollback_on_error(uow, added).await?;
    uow.commit().await?;

    Ok(image)
}

/// 対象のロックを持ったまま実体を保存するので、同時の追加は直列になり、上限を超えない。
/// 実体を保存してから行を作るので、取得できる画像には必ず実体がある（失敗すると実体だけが残り得る）
async fn add_to_locked_target<U: UnitOfWork, S: ObjectStorage>(
    uow: &mut U,
    storage: &S,
    target: ImageTarget,
    user: &User,
    bytes: Vec<u8>,
) -> Result<ImageWithUrl, Error> {
    let repo = uow.image_repository();
    let Some(image_count) = repo.count_locking_target(&target, user.id()).await? else {
        return Err(match target {
            ImageTarget::Trial(_) => Error::TrialNotFound,
            ImageTarget::Step(..) => Error::StepNotFound,
        });
    };

    let command = add_image::Command {
        bytes: &bytes,
        image_count,
    };
    let image = add_image::run(target, command).map_err(Error::Domain)?;

    storage
        .put(&object_key(image.id()), bytes, CONTENT_TYPE)
        .await?;
    let added = with_url(storage, image).await?;
    repo.insert(&added.image).await?;

    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::user::UserId;
    use crate::domain::validators::image::test_jpeg::jpeg;
    use crate::use_case::image::test_support::seed_completed_trial;
    use crate::use_case::test::{test_owner, test_user, FakeObjectStorage, MockUnitOfWork};

    fn input(trial_id: &TrialId, step_id: Option<&StepId>) -> Input {
        Input {
            user: test_user(),
            trial_id: trial_id.0,
            step_id: step_id.map(|id| id.0),
            bytes: jpeg(10, 10),
        }
    }

    async fn image_count(uow: &mut MockUnitOfWork, target: &ImageTarget) -> usize {
        uow.image_repository()
            .find_by_target(target, &test_owner())
            .await
            .unwrap()
            .len()
    }

    #[tokio::test]
    async fn test_execute_adds_to_completed_trial_and_step() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let (trial_id, step_id) = seed_completed_trial(&mut uow).await;

        let on_trial = execute(&mut uow, &storage, input(&trial_id, None))
            .await
            .unwrap();
        let on_step = execute(&mut uow, &storage, input(&trial_id, Some(&step_id)))
            .await
            .unwrap();

        assert_eq!(
            on_trial.image.target(),
            &ImageTarget::Trial(trial_id.clone())
        );
        assert_eq!(
            on_step.image.target(),
            &ImageTarget::Step(trial_id, step_id)
        );
        for added in [&on_trial, &on_step] {
            let key = format!("images/{}.jpg", added.image.id().0);
            assert!(storage.keys().contains(&key));
            assert_eq!(added.url, format!("fake://{key}?expires=3600"));
        }
        assert_eq!(uow.commit_count(), 2);
    }

    #[tokio::test]
    async fn test_execute_rejects_invalid_content_without_looking_up_the_target() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let mut invalid = input(&TrialId::new(), None);
        invalid.bytes = b"text".to_vec();

        let result = execute(&mut uow, &storage, invalid).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(add_image::Error::InvalidFormat)
        );
        assert_eq!(uow.rollback_count(), 0, "begin していない");
        assert!(storage.keys().is_empty());
    }

    #[tokio::test]
    async fn test_execute_returns_not_found_for_missing_or_other_users_target() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let (trial_id, step_id) = seed_completed_trial(&mut uow).await;
        let other = User::from_raw(UserId::new());

        let mut others_trial = input(&trial_id, None);
        others_trial.user = other.clone();
        let mut others_step = input(&trial_id, Some(&step_id));
        others_step.user = other;

        for (input, expected) in [
            (input(&TrialId::new(), None), Error::TrialNotFound),
            (others_trial, Error::TrialNotFound),
            (input(&trial_id, Some(&StepId::new())), Error::StepNotFound),
            (others_step, Error::StepNotFound),
        ] {
            let result = execute(&mut uow, &storage, input).await;
            assert_eq!(result.unwrap_err(), expected);
        }
        assert_eq!(uow.rollback_success_count(), 4);
        assert!(storage.keys().is_empty());
    }

    #[tokio::test]
    async fn test_execute_rejects_the_eleventh_image() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let (trial_id, _) = seed_completed_trial(&mut uow).await;
        for _ in 0..10 {
            execute(&mut uow, &storage, input(&trial_id, None))
                .await
                .unwrap();
        }

        let result = execute(&mut uow, &storage, input(&trial_id, None)).await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(add_image::Error::LimitExceeded)
        );
        assert_eq!(uow.rollback_success_count(), 1);
        assert_eq!(storage.keys().len(), 10);
    }

    #[tokio::test]
    async fn test_execute_saves_no_image_when_storing_the_object_fails() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::failing_put();
        let (trial_id, _) = seed_completed_trial(&mut uow).await;

        let result = execute(&mut uow, &storage, input(&trial_id, None)).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_success_count(), 1);
        assert_eq!(uow.commit_count(), 0);
        assert_eq!(
            image_count(&mut uow, &ImageTarget::Trial(trial_id)).await,
            0
        );
    }

    /// 実体だけが残るのは許容する
    #[tokio::test]
    async fn test_execute_rolls_back_when_insert_fails() {
        let mut uow = MockUnitOfWork::default();
        let storage = FakeObjectStorage::default();
        let (trial_id, _) = seed_completed_trial(&mut uow).await;
        uow.fail_save();

        let result = execute(&mut uow, &storage, input(&trial_id, None)).await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(uow.rollback_success_count(), 1);
        assert_eq!(uow.commit_count(), 0);
        assert_eq!(
            image_count(&mut uow, &ImageTarget::Trial(trial_id)).await,
            0
        );
    }
}
