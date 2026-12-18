//! TrialRepository トレイト

use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;
use crate::ports::scope::trial_scope::TrialScope;

#[async_trait::async_trait]
pub trait TrialRepository: Send + Sync {
    /// `owner_id` のユーザーが所有する Project の Trial だけを対象にする。他のユーザーの Trial は存在しない場合と同じく `None` を返す。
    async fn find_by_id(
        &self,
        id: &TrialId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Option<Trial>, RepositoryError>;

    async fn find_all_by_project(
        &self,
        project_id: &ProjectId,
        owner_id: &UserId,
        scope: TrialScope,
    ) -> Result<Vec<Trial>, RepositoryError>;

    /// Trialを保存（新規作成または更新）する
    async fn save(&self, trial: &Trial, scope: TrialScope) -> Result<(), RepositoryError>;
}
