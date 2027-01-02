use crate::domain::errors::accessor_error;
use crate::domain::validators::accessor::accessor_validator;
use uuid::Uuid;

use crate::domain::models::accessor::Accessor;
use crate::domain::models::project::ProjectId;
use crate::domain::models::trial::Trial;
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
    project_id: Uuid,
    accessor: &Accessor,
    scope: TrialScope,
    summary: ReviewSummaryRequest,
) -> Result<Vec<Trial>, Error> {
    let user = accessor_validator::require_login(accessor).map_err(Error::Accessor)?;
    let mut trials = uow
        .trial_repository()
        .find_all_by_project(&ProjectId(project_id), user.id(), scope)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    load_review_summaries(uow, user.id(), accessor.browser_id(), &mut trials, summary)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;
    Ok(trials)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::accessor::BrowserId;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::trial::TrialId;
    use crate::domain::models::trial_review::TrialReview;
    use crate::domain::models::user::UserId;
    use crate::ports::trial_review_repository::TrialReviewRepository;
    use crate::use_case::test::{test_accessor, test_owner, MockUnitOfWork};

    #[tokio::test]
    async fn test_list_trials_by_project_returns_only_matching_project() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&test_owner()).await;
        let other_project_id = uow.seed_project(&test_owner()).await;

        let trial1 = Trial::new(project_id.clone(), Some("A".to_string()), None);
        let trial2 = Trial::new(project_id.clone(), Some("B".to_string()), None);
        let other_trial = Trial::new(other_project_id.clone(), Some("Other".to_string()), None);

        uow.trial_repository().save(&trial1).await.unwrap();
        uow.trial_repository().save(&trial2).await.unwrap();
        uow.trial_repository().save(&other_trial).await.unwrap();

        let result = execute(
            &mut uow,
            project_id.0,
            &test_accessor(),
            TrialScope::Parameter,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert!(result.is_ok());
        let trials = result.unwrap();
        assert_eq!(trials.len(), 2);
        assert!(trials.iter().all(|t| t.project_id() == &project_id));
    }

    #[tokio::test]
    async fn test_list_trials_by_project_returns_empty_for_project_owned_by_another_user() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&UserId::new()).await;
        let trial = Trial::new(project_id.clone(), None, None);
        uow.trial_repository().save(&trial).await.unwrap();

        let result = execute(
            &mut uow,
            project_id.0,
            &test_accessor(),
            TrialScope::Parameter,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_trials_by_project_empty() {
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
        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_trials_by_project_attaches_each_summary_with_one_tally() {
        let mut uow = MockUnitOfWork::default();
        let project_id = uow.seed_project(&test_owner()).await;
        let mut rated = Trial::new(project_id.clone(), None, None);
        rated.complete(None);
        let unrated = Trial::new(project_id.clone(), None, None);
        uow.trial_repository().save(&rated).await.unwrap();
        uow.trial_repository().save(&unrated).await.unwrap();
        let review = TrialReview::new(
            rated.id().clone(),
            Some(test_owner()),
            BrowserId(Uuid::new_v4()),
            4,
        );
        uow.trial_review_repository().save(&review).await.unwrap();

        let result = execute(
            &mut uow,
            project_id.0,
            &test_accessor(),
            TrialScope::Trial,
            ReviewSummaryRequest::Include,
        )
        .await
        .unwrap();

        let my_rating = |id: &TrialId| {
            let found = result.iter().find(|t| t.id() == id).unwrap();
            found.review_summary().unwrap().my_rating
        };
        assert_eq!(my_rating(rated.id()), Some(4));
        assert_eq!(my_rating(unrated.id()), None);
        assert_eq!(uow.tally_count(), 1);
    }
}
