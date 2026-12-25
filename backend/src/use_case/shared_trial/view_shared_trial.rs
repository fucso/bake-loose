use uuid::Uuid;

use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::Reviewer;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::UnitOfWork;

use super::{find_completed, Error, SharedTrialView};

pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    trial_id: Uuid,
    reviewer: &Reviewer,
) -> Result<SharedTrialView, Error> {
    let trial = find_completed(uow, &TrialId(trial_id)).await?;
    let standing = uow
        .trial_review_repository()
        .standing(trial.id(), reviewer)
        .await?;
    Ok(SharedTrialView { trial, standing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::trial_review::{BrowserId, ReviewerStanding};
    use crate::domain::models::user::UserId;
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

    fn guest() -> Reviewer {
        Reviewer::Guest {
            browser_id: BrowserId(Uuid::new_v4()),
        }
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
        let reviewer = Reviewer::LoggedIn {
            user_id: UserId::new(),
            browser_id: BrowserId(Uuid::new_v4()),
        };
        rate_shared_trial::execute(
            &mut uow,
            rate_shared_trial::Input {
                trial_id,
                reviewer: reviewer.clone(),
                rating: 0,
            },
        )
        .await
        .unwrap();

        let view = execute(&mut uow, trial_id, &reviewer).await.unwrap();

        assert_eq!(view.standing.my_rating, Some(0));
    }
}
