use crate::domain::errors::accessor_error;
use crate::domain::validators::accessor::accessor_validator;
use std::slice;

use uuid::Uuid;

use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::scope::review_summary_request::ReviewSummaryRequest;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::UnitOfWork;
use crate::use_case::trial_review::load_review_summaries;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    Infrastructure(String),
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    id: Uuid,
    accessor: &Accessor,
    scope: TrialScope,
    summary: ReviewSummaryRequest,
) -> Result<Option<Trial>, Error> {
    let user = accessor_validator::require_login(accessor).map_err(Error::Accessor)?;
    let found = uow
        .trial_repository()
        .find_by_id(&TrialId(id), user.id(), scope)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;
    let Some(mut trial) = found else {
        return Ok(None);
    };

    load_review_summaries(
        uow,
        user.id(),
        accessor.browser_id(),
        slice::from_mut(&mut trial),
        summary,
    )
    .await
    .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;
    Ok(Some(trial))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::user::UserId;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};

    #[tokio::test]
    async fn test_get_trial_returns_specified_trial_from_multiple() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&test_owner()).await;
        let target = Trial::new(project_id.clone(), Some("対象".to_string()), None);
        let other = Trial::new(project_id.clone(), Some("別".to_string()), None);
        let target_id = target.id().clone();

        uow.trial_repository().save(&other).await.unwrap();
        uow.trial_repository().save(&target).await.unwrap();

        let result = execute(
            &mut uow,
            target_id.0,
            &test_accessor(),
            TrialScope::Parameter,
            ReviewSummaryRequest::Skip,
        )
        .await;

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
        uow.trial_repository().save(&trial).await.unwrap();

        let result = execute(
            &mut uow,
            trial.id().0,
            &test_accessor(),
            TrialScope::Parameter,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_get_trial_not_found() {
        let mut uow = MockUnitOfWork::default();
        let result = execute(
            &mut uow,
            Uuid::new_v4(),
            &test_accessor(),
            TrialScope::Parameter,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }
}
