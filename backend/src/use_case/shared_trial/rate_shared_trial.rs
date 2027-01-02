use uuid::Uuid;

use crate::domain::actions::trial_review::rate_trial;
use crate::domain::errors::trial_review_error;
use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::TrialId;
use crate::ports::trial_review_repository::{
    GuestSaveOutcome, ReviewerStanding, TrialReviewRepository,
};
use crate::ports::UnitOfWork;
use crate::use_case::trial_review::{claim_guest_reviews, save_review};

use super::{find_completed, Error, SharedTrialView};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub trial_id: Uuid,
    pub accessor: Accessor,
    pub rating: i32,
}

pub async fn execute<U: UnitOfWork>(uow: &mut U, input: Input) -> Result<SharedTrialView, Error> {
    let trial = find_completed(uow, &TrialId(input.trial_id)).await?;
    let rating = u8::try_from(input.rating)
        .map_err(|_| Error::Domain(trial_review_error::Error::RatingOutOfRange))?;

    let review = rate_trial::run(
        &trial,
        rate_trial::Command {
            accessor: input.accessor.clone(),
            rating,
        },
    )
    .map_err(Error::Domain)?;

    if let Some(user_id) = input.accessor.user_id() {
        claim_guest_reviews::execute(uow, user_id, input.accessor.browser_id()).await?;
    }
    uow.begin()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    match input.accessor.user_id() {
        Some(_) => save_review(uow, &review).await?,
        None => {
            let result = uow.trial_review_repository().save_guest(&review).await;
            match result {
                Ok(GuestSaveOutcome::Saved) => {}
                Ok(GuestSaveOutcome::BlockedByLoggedInReview) => {
                    if let Err(e) = uow.rollback().await {
                        log::error!("rollback failed: {:?}", e);
                    }
                    return Err(Error::LoginRequired);
                }
                Err(error) => {
                    if let Err(e) = uow.rollback().await {
                        log::error!("rollback failed: {:?}", e);
                    }
                    return Err(error.into());
                }
            }
        }
    }

    uow.commit()
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(SharedTrialView {
        trial,
        standing: ReviewerStanding {
            my_rating: Some(review.rating()),
            requires_login: false,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::accessor::BrowserId;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::user::User;
    use crate::ports::TrialRepository;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    async fn seed_trial(uow: &mut MockUnitOfWork, completed: bool) -> Uuid {
        let project_id = uow.seed_project(&test_owner()).await;
        let mut trial = Trial::new(project_id, None, None);
        if completed {
            trial.complete(None);
        }
        let id = trial.id().0;
        uow.trial_repository().save(&trial).await.unwrap();
        id
    }

    fn input(trial_id: Uuid, accessor: &Accessor, rating: i32) -> Input {
        Input {
            trial_id,
            accessor: accessor.clone(),
            rating,
        }
    }

    fn guest(browser_id: BrowserId) -> Accessor {
        Accessor::guest(Some(browser_id))
    }

    fn logged_in(browser_id: BrowserId) -> Accessor {
        Accessor::logged_in(User::new(), Some(browser_id))
    }

    #[tokio::test]
    async fn test_guest_rates_and_overwrites() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        let accessor = guest(BrowserId(Uuid::new_v4()));

        execute(&mut uow, input(trial_id, &accessor, 2))
            .await
            .unwrap();
        let view = execute(&mut uow, input(trial_id, &accessor, 5))
            .await
            .unwrap();

        assert_eq!(view.standing.my_rating, Some(5));
        let tally = uow
            .trial_review_repository()
            .tally_by_trials(&[TrialId(trial_id)], &test_owner())
            .await
            .unwrap();
        assert_eq!(tally[&TrialId(trial_id)].others_count, 1);
        assert_eq!(tally[&TrialId(trial_id)].others_rating_sum, 5);
    }

    #[tokio::test]
    async fn test_guest_is_rejected_after_same_browser_rated_logged_in() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        let browser = BrowserId(Uuid::new_v4());
        execute(&mut uow, input(trial_id, &logged_in(browser), 4))
            .await
            .unwrap();

        let result = execute(&mut uow, input(trial_id, &guest(browser), 1)).await;

        assert_eq!(result.unwrap_err(), Error::LoginRequired);
        assert_eq!(uow.rollback_success_count(), 1);
        let standing = uow
            .trial_review_repository()
            .standing(&TrialId(trial_id), &guest(browser))
            .await
            .unwrap();
        assert!(standing.requires_login);
        assert_eq!(standing.my_rating, Some(4));
    }

    #[tokio::test]
    async fn test_other_browser_can_still_rate_as_guest() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        execute(
            &mut uow,
            input(trial_id, &logged_in(BrowserId(Uuid::new_v4())), 4),
        )
        .await
        .unwrap();

        let result = execute(
            &mut uow,
            input(trial_id, &guest(BrowserId(Uuid::new_v4())), 1),
        )
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_rejects_in_progress_unknown_and_out_of_range() {
        let mut uow = MockUnitOfWork::default();
        let in_progress = seed_trial(&mut uow, false).await;
        let completed = seed_trial(&mut uow, true).await;
        let accessor = guest(BrowserId(Uuid::new_v4()));

        assert_eq!(
            execute(&mut uow, input(in_progress, &accessor, -1))
                .await
                .unwrap_err(),
            Error::NotFound
        );
        assert_eq!(
            execute(&mut uow, input(Uuid::new_v4(), &accessor, 3))
                .await
                .unwrap_err(),
            Error::NotFound
        );
        assert_eq!(
            execute(&mut uow, input(completed, &accessor, 6))
                .await
                .unwrap_err(),
            Error::Domain(trial_review_error::Error::RatingOutOfRange)
        );
    }

    #[tokio::test]
    async fn test_rolls_back_when_save_fails() {
        for accessor in [
            guest(BrowserId(Uuid::new_v4())),
            logged_in(BrowserId(Uuid::new_v4())),
        ] {
            let mut uow = MockUnitOfWork::default();
            let trial_id = seed_trial(&mut uow, true).await;
            uow.fail_save();

            let result = execute(&mut uow, input(trial_id, &accessor, 3)).await;

            assert!(matches!(result, Err(Error::Infrastructure(_))));
            assert_eq!(
                uow.rollback_success_count(),
                1,
                "ROLLBACK が発行されていない"
            );
            assert_eq!(uow.commit_count(), 0);
        }
    }

    #[tokio::test]
    async fn test_logged_in_rating_claims_guest_review_of_the_browser() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        let browser = BrowserId(Uuid::new_v4());
        execute(&mut uow, input(trial_id, &guest(browser), 2))
            .await
            .unwrap();

        execute(&mut uow, input(trial_id, &logged_in(browser), 5))
            .await
            .unwrap();

        let tally = uow
            .trial_review_repository()
            .tally_by_trials(&[TrialId(trial_id)], &test_owner())
            .await
            .unwrap();
        assert_eq!(tally[&TrialId(trial_id)].others_count, 1);
        assert_eq!(tally[&TrialId(trial_id)].others_rating_sum, 5);
    }
}
