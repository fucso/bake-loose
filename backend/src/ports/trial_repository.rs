use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::scope::trial_scope::TrialScope;

#[async_trait::async_trait]
pub trait TrialRepository: Send + Sync {
    async fn find_by_id(
        &self,
        id: &TrialId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError>;

    /// 所有者を問わず、工程を含まない Trial を返す。共有リンク専用で、呼び出し側が公開してよい項目だけを使う。
    async fn find_for_sharing(&self, id: &TrialId) -> Result<Option<Trial>, RepositoryError>;

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError>;

    async fn save(&self, trial: &Trial) -> Result<(), RepositoryError>;
}
