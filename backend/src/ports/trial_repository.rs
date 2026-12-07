//! TrialRepository トレイト

use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::error::RepositoryError;

/// find/save が処理対象とする Trial 集約のレイヤー深さ
///
/// 段階的な depth の順序を持つ（`Trial` < `Step` < `Parameter`）。
/// `Default` は実装しない。save に `Parameter` を暗黙に渡すと全 Step/Parameter を
/// 洗い替えるため、find/save とも呼び出し側が scope を必ず明示する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrialScope {
    /// Trial本体のみ（Step/Parameterは含まない）
    Trial,
    /// Trial + Step（Parameterは含まない）
    Step,
    /// Trial + Step + Parameter（従来の全量取得・全量保存と同等）
    Parameter,
}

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

    /// Trialを保存（新規作成または更新）する
    async fn save(&self, trial: &Trial, scope: TrialScope) -> Result<(), RepositoryError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trial_scope_orders_by_depth() {
        assert!(TrialScope::Trial < TrialScope::Step);
        assert!(TrialScope::Step < TrialScope::Parameter);
        assert!(TrialScope::Trial < TrialScope::Parameter);
    }
}
