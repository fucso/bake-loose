use uuid::Uuid;

use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::TrialId;
use crate::domain::validators::accessor::accessor_validator;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::UnitOfWork;
use crate::use_case::trial_review::claim_guest_reviews;

use super::{find_completed, Error, SharedTrialView};

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    trial_id: Uuid,
    accessor: &Accessor,
) -> Result<SharedTrialView, Error> {
    accessor_validator::require_browser_id(accessor).map_err(Error::Accessor)?;
    let trial = find_completed(uow, &TrialId(trial_id)).await?;
    if let Some(user_id) = accessor.user_id() {
        claim_guest_reviews::execute(uow, user_id, accessor.browser_id()).await?;
    }
    let standing = uow
        .trial_review_repository()
        .standing(trial.id(), accessor)
        .await?;
    Ok(SharedTrialView { trial, standing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::accessor::BrowserId;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::user::User;
    use crate::ports::ReviewerStanding;
    use crate::ports::TrialRepository;
    use crate::use_case::shared_trial::rate_shared_trial;
    use crate::use_case::test::{test_owner, MockUnitOfWork};

    async fn seed_trial(uow: &mut MockUnitOfWork, completed: bool) -> Uuid {
        let project_id = uow.seed_project(&test_owner()).await;
        let mut trial = Trial::new(project_id, Some("共有".to_string()), None);
        if completed {
            trial.complete(None);
        }
        let id = trial.id().0;
        uow.trial_repository().save(&trial).await.unwrap();
        id
    }

    fn guest() -> Accessor {
        Accessor::guest(Some(BrowserId(Uuid::new_v4())))
    }

    #[tokio::test]
    async fn test_shows_completed_trial_of_another_owner_to_anyone() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;

        let view = execute(&mut uow, trial_id, &guest()).await.unwrap();

        assert_eq!(view.trial.name(), Some("共有"));
        assert_eq!(view.standing, ReviewerStanding::default());
    }

    #[tokio::test]
    async fn test_in_progress_and_unknown_trials_are_both_not_found() {
        let mut uow = MockUnitOfWork::default();
        let in_progress = seed_trial(&mut uow, false).await;

        let a = execute(&mut uow, in_progress, &guest()).await.unwrap_err();
        let b = execute(&mut uow, Uuid::new_v4(), &guest())
            .await
            .unwrap_err();

        assert_eq!(a, Error::NotFound);
        assert_eq!(a, b);
    }

    #[tokio::test]
    async fn test_returns_the_reviewers_own_rating() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        let accessor = Accessor::logged_in(User::new(), Some(BrowserId(Uuid::new_v4())));
        rate_shared_trial::execute(
            &mut uow,
            rate_shared_trial::Input {
                trial_id,
                accessor: accessor.clone(),
                rating: 0,
            },
        )
        .await
        .unwrap();

        let view = execute(&mut uow, trial_id, &accessor).await.unwrap();

        assert_eq!(view.standing.my_rating, Some(0));
    }

    #[tokio::test]
    async fn test_logged_in_viewer_sees_guest_rating_of_the_browser() {
        let mut uow = MockUnitOfWork::default();
        let trial_id = seed_trial(&mut uow, true).await;
        let browser = BrowserId(Uuid::new_v4());
        rate_shared_trial::execute(
            &mut uow,
            rate_shared_trial::Input {
                trial_id,
                accessor: Accessor::guest(Some(browser)),
                rating: 3,
            },
        )
        .await
        .unwrap();

        let accessor = Accessor::logged_in(User::new(), Some(browser));
        let view = execute(&mut uow, trial_id, &accessor).await.unwrap();

        assert_eq!(view.standing.my_rating, Some(3));
    }
}
