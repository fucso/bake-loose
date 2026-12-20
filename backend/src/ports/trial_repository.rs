use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::error::RepositoryError;
use crate::ports::scope::trial_scope::TrialScope;

#[async_trait::async_trait]
pub trait TrialRepository: Send + Sync {
    async fn find_by_id(
        &self,
        id: &TrialId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError>;

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError>;

    /// 記録された変更（[`Trial::changes`]）だけを書き込む。
    /// 更新・削除の対象が存在しない場合は `RepositoryError::NotFound` を返す。
    async fn save(&self, trial: &Trial) -> Result<(), RepositoryError>;
}
