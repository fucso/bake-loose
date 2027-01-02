use crate::ports::error::RepositoryError;
use crate::ports::image_repository::ImageRepository;
use crate::ports::project_repository::ProjectRepository;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::user_repository::UserRepository;

/// 永続化は `save_project` / `save_trial` 経由で行い、リポジトリを直接呼ばない。
/// リポジトリはトランザクションの `Arc` を clone して保持するため、一時値が生存したまま
/// `rollback()` すると `Arc::try_unwrap` が失敗し、明示的な `ROLLBACK` が発行されない。
#[async_trait::async_trait]
pub trait UnitOfWork: Send + Sync {
    type ProjectRepo: ProjectRepository;

    type TrialRepo: TrialRepository;

    type UserRepo: UserRepository;

    type ImageRepo: ImageRepository;

    fn project_repository(&mut self) -> Self::ProjectRepo;

    fn trial_repository(&mut self) -> Self::TrialRepo;

    fn user_repository(&mut self) -> Self::UserRepo;

    fn image_repository(&mut self) -> Self::ImageRepo;

    async fn begin(&mut self) -> Result<(), RepositoryError>;

    async fn commit(&mut self) -> Result<(), RepositoryError>;

    async fn rollback(&mut self) -> Result<(), RepositoryError>;
}
