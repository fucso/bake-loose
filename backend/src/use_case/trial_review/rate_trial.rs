use std::slice;

use uuid::Uuid;

use crate::domain::actions::trial_review::rate_trial;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_review::{BrowserId, Reviewer};
use crate::domain::models::user::UserId;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

use super::{load_review_summaries, save_review};
use crate::ports::scope::review_summary_request::ReviewSummaryRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub owner_id: UserId,
    pub trial_id: Uuid,
    pub browser_id: BrowserId,
    pub rating: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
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
    let mut trial = uow
        .trial_repository()
        .find_by_id(&TrialId(input.trial_id), &input.owner_id, return_scope)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?
        .ok_or(Error::NotFound)?;

    let owner_id = input.owner_id;
    let command = rate_trial::Command {
        reviewer: Reviewer::LoggedIn {
            user_id: owner_id.clone(),
            browser_id: input.browser_id,
        },
        rating: input.rating,
    };
    let review = rate_trial::run(&trial, command).map_err(Error::Domain)?;

    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    save_review(uow, &review).await?;

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    load_review_summaries(uow, &owner_id, slice::from_mut(&mut trial), summary)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;
    Ok(trial)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::trial::TrialStatus;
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

    fn input(trial_id: Uuid, rating: u8) -> Input {
        Input {
            owner_id: test_owner(),
            trial_id,
            browser_id: BrowserId(Uuid::new_v4()),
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
}
