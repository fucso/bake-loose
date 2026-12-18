//! get_trial ユースケース
//!
//! IDでTrialを取得する。

use uuid::Uuid;

use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::user::UserId;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::UnitOfWork;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Infrastructure(String),
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    id: Uuid,
    owner_id: &UserId,
    scope: TrialScope,
) -> Result<Option<Trial>, Error> {
    uow.trial_repository()
        .find_by_id(&TrialId(id), owner_id, scope)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::user::UserId;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    #[tokio::test]
    async fn test_get_trial_returns_specified_trial_from_multiple() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&test_owner()).await;
        let target = Trial::new(project_id.clone(), Some("対象".to_string()), None);
        let other = Trial::new(project_id.clone(), Some("別".to_string()), None);
        let target_id = target.id().clone();

        uow.trial_repository()
            .save(&other, TrialScope::Parameter)
            .await
            .unwrap();
        uow.trial_repository()
            .save(&target, TrialScope::Parameter)
            .await
            .unwrap();

        let result = execute(&mut uow, target_id.0, &test_owner(), TrialScope::Parameter).await;

        assert!(result.is_ok());
        let found = result.unwrap().unwrap();
        assert_eq!(found.id(), &target_id);
        assert_eq!(found.name(), Some("対象"));
    }

    #[tokio::test]
    async fn test_get_trial_returns_none_for_trial_owned_by_another_user() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&UserId::new()).await;
        let trial = Trial::new(project_id, None, None);
        uow.trial_repository()
            .save(&trial, TrialScope::Parameter)
            .await
            .unwrap();

        let result = execute(&mut uow, trial.id().0, &test_owner(), TrialScope::Parameter).await;

        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_get_trial_not_found() {
        let mut uow = MockUnitOfWork::default();
        let result = execute(
            &mut uow,
            Uuid::new_v4(),
            &test_owner(),
            TrialScope::Parameter,
        )
        .await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }
}
