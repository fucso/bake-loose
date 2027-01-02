use crate::domain::errors::accessor_error;
use crate::domain::validators::accessor::accessor_validator;
use std::slice;

use uuid::Uuid;

use crate::domain::actions::trial_review::rate_trial;
use crate::domain::errors::trial_review_error;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::{Trial, TrialId};
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{claim_guest_reviews, load_review_summaries, save_review};
use crate::ports::scope::review_summary_request::ReviewSummaryRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub accessor: Accessor,
    pub trial_id: Uuid,
    pub rating: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    NotFound,
    Domain(rate_trial::Error),
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::NotFound { .. } => Error::NotFound,
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    input: Input,
    return_scope: TrialScope,
    summary: ReviewSummaryRequest,
) -> Result<Trial, Error> {
    let user = accessor_validator::require_login(&input.accessor).map_err(Error::Accessor)?;
    let rating = u8::try_from(input.rating)
        .map_err(|_| Error::Domain(trial_review_error::Error::RatingOutOfRange))?;
    let mut trial = uow
        .trial_repository()
        .find_by_id(&TrialId(input.trial_id), user.id(), return_scope)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?
        .ok_or(Error::NotFound)?;

    let command = rate_trial::Command {
        accessor: input.accessor.clone(),
        rating,
    };
    let review = rate_trial::run(&trial, command).map_err(Error::Domain)?;

    claim_guest_reviews::execute(uow, user.id(), input.accessor.browser_id()).await?;
    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_review(uow, &review).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    load_review_summaries(
        uow,
        user.id(),
        input.accessor.browser_id(),
        slice::from_mut(&mut trial),
        summary,
    )
    .await
    .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;
    Ok(trial)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::accessor::BrowserId;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::trial::TrialStatus;
    use crate::domain::models::trial_review::TrialReview;
    use crate::domain::models::user::{User, UserId};
    use crate::ports::TrialReviewRepository;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    async fn seed_trial(uow: &mut MockUnitOfWork, owner: &UserId, completed: bool) -> Uuid {
        let project_id = uow.seed_project(owner).await;
        let mut trial = Trial::new(project_id, None, None);
        if completed {
            trial.complete(None);
        }
        let id = trial.id().0;
        uow.trial_repository().save(&trial).await.unwrap();
        id
    }

    fn input(trial_id: Uuid, rating: i32) -> Input {
        Input {
            accessor: Accessor::logged_in(
                User::from_raw(test_owner()),
                Some(BrowserId(Uuid::new_v4())),
            ),
            trial_id,
            rating,
        }
    }

    #[tokio::test]
    async fn test_rates_completed_trial_and_overwrites_on_second_call() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), true).await;

        let trial = execute(
            &mut uow,
            input(trial_id, 2),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await
        .unwrap();
        assert_eq!(trial.status(), &TrialStatus::Completed);
        execute(
            &mut uow,
            input(trial_id, 0),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await
        .unwrap();

        let tally = uow
            .trial_review_repository()
            .tally_by_trials(&[TrialId(trial_id)], &test_owner())
            .await
            .unwrap();
        assert_eq!(tally[&TrialId(trial_id)].my_rating, Some(0));
        assert_eq!(uow.commit_count(), 2);
    }

    #[tokio::test]
    async fn test_rejects_trial_in_progress() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), false).await;

        let result = execute(
            &mut uow,
            input(trial_id, 3),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(rate_trial::Error::TrialNotCompleted)
        );
    }

    #[tokio::test]
    async fn test_rejects_out_of_range_rating() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), true).await;

        let result = execute(
            &mut uow,
            input(trial_id, 6),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(rate_trial::Error::RatingOutOfRange)
        );
    }

    #[tokio::test]
    async fn test_rejects_guest_before_finding_the_trial() {
        let mut uow = MockUnitOfWork::default();
        let input = Input {
            accessor: Accessor::guest(Some(BrowserId(Uuid::new_v4()))),
            trial_id: Uuid::new_v4(),
            rating: 3,
        };

        let result = execute(
            &mut uow,
            input,
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert_eq!(
            result.unwrap_err(),
            Error::Accessor(accessor_error::Error::NotLoggedIn)
        );
    }

    #[tokio::test]
    async fn test_rejects_missing_browser_id() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), true).await;
        let input = Input {
            accessor: Accessor::logged_in(User::from_raw(test_owner()), None),
            trial_id,
            rating: 3,
        };

        let result = execute(
            &mut uow,
            input,
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert_eq!(
            result.unwrap_err(),
            Error::Domain(rate_trial::Error::Accessor(
                accessor_error::Error::MissingBrowserId
            ))
        );
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_returns_not_found_for_another_users_trial() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &UserId::new(), true).await;

        let result = execute(
            &mut uow,
            input(trial_id, 3),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert_eq!(result.unwrap_err(), Error::NotFound);
    }

    #[tokio::test]
    async fn test_rolls_back_when_save_fails() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), true).await;
        uow.fail_save();

        let result = execute(
            &mut uow,
            input(trial_id, 3),
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await;

        assert!(matches!(result, Err(Error::Infrastructure(_))));
        assert_eq!(
            uow.rollback_success_count(),
            1,
            "ROLLBACK が実際に発行されていない"
        );
        assert_eq!(uow.commit_count(), 0);
    }

    #[tokio::test]
    async fn test_claims_guest_review_of_the_browser_before_saving() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, &test_owner(), true).await;
        let browser = BrowserId(Uuid::new_v4());
        let guest_review = TrialReview::new(TrialId(trial_id), None, browser, 1);
        uow.trial_review_repository()
            .save(&guest_review)
            .await
            .unwrap();
        let input = Input {
            accessor: Accessor::logged_in(User::from_raw(test_owner()), Some(browser)),
            trial_id,
            rating: 4,
        };

        execute(
            &mut uow,
            input,
            TrialScope::Trial,
            ReviewSummaryRequest::Skip,
        )
        .await
        .unwrap();

        let tally = uow
            .trial_review_repository()
            .tally_by_trials(&[TrialId(trial_id)], &test_owner())
            .await
            .unwrap();
        assert_eq!(tally[&TrialId(trial_id)].my_rating, Some(4));
        assert_eq!(tally[&TrialId(trial_id)].others_count, 0);
    }
}
