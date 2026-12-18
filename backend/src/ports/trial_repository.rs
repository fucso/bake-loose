use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::error::RepositoryError;

/// `Default` は実装しない。save に `Parameter` を暗黙に渡すと全 Step/Parameter を洗い替えるため、呼び出し側に scope を明示させる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrialScope {
    Trial,
    Step,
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
