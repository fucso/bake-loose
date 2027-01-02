pub mod claim_guest_reviews;
pub mod rate_trial;

use crate::domain::models::accessor::BrowserId;
use crate::domain::models::trial::review_summary::ReviewSummary;
use crate::domain::models::trial::{Trial, TrialId};
use crate::domain::models::trial_review::TrialReview;
use crate::domain::models::user::UserId;
use crate::ports::scope::review_summary_request::ReviewSummaryRequest;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

pub(crate) async fn save_review<U: UnitOfWork>(
    uow: &mut U,
    review: &TrialReview,
) -> Result<(), RepositoryError> {
    let save_result = {
        let repo = uow.trial_review_repository();
        repo.save(review).await
    };

    rollback_on_error(uow, save_result).await
}

pub(crate) async fn load_review_summaries<U: UnitOfWork>(
    uow: &mut U,
    owner_id: &UserId,
    browser_id: Option<BrowserId>,
    trials: &mut [Trial],
    request: ReviewSummaryRequest,
) -> Result<(), RepositoryError> {
    claim_guest_reviews::execute(uow, owner_id, browser_id).await?;
    if request == ReviewSummaryRequest::Skip {
        return Ok(());
    }

    let trial_ids: Vec<TrialId> = trials.iter().map(|t| t.id().clone()).collect();
    let tallies = uow
        .trial_review_repository()
        .tally_by_trials(&trial_ids, owner_id)
        .await?;
    for trial in trials {
        let tally = tallies.get(trial.id()).copied().unwrap_or_default();
        trial.set_review_summary(ReviewSummary::from_tally(tally));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::TrialRepository;
    use crate::use_case::test::{test_owner, MockUnitOfWork};
    use std::slice;
    use uuid::Uuid;

    async fn seed_trial(uow: &mut MockUnitOfWork) -> Trial {
        let project_id = uow.seed_project(&test_owner()).await;
        let mut trial = Trial::new(project_id, None, None);
        trial.complete(None);
        uow.trial_repository().save(&trial).await.unwrap();
        trial
    }

    async fn review(uow: &mut MockUnitOfWork, trial: &Trial, user: Option<UserId>, rating: u8) {
        let review = TrialReview::new(trial.id().clone(), user, BrowserId(Uuid::new_v4()), rating);
        uow.trial_review_repository().save(&review).await.unwrap();
    }

    async fn summary_of(uow: &mut MockUnitOfWork, mut trial: Trial) -> Option<ReviewSummary> {
        load_review_summaries(
            uow,
            &test_owner(),
            None,
            slice::from_mut(&mut trial),
            ReviewSummaryRequest::Include,
        )
        .await
        .unwrap();
        trial.review_summary()
    }

    #[tokio::test]
    async fn test_weights_own_review_as_two_others() {
        let mut uow = MockUnitOfWork::default();
        let trial = seed_trial(&mut uow).await;
        review(&mut uow, &trial, Some(test_owner()), 5).await;
        for i in 0..4 {
            let user = (i % 2 == 0).then(UserId::new);
            review(&mut uow, &trial, user, 3).await;
        }

        let summary = summary_of(&mut uow, trial).await.unwrap();

        assert_eq!(summary.my_rating, Some(5));
        assert_eq!(summary.others_count, 4);
        assert_eq!(summary.weighted_average, Some(22.0 / 6.0));
    }

    #[tokio::test]
    async fn test_trial_without_reviews_has_empty_summary() {
        let mut uow = MockUnitOfWork::default();
        let trial = seed_trial(&mut uow).await;

        let summary = summary_of(&mut uow, trial).await;

        assert_eq!(summary, Some(ReviewSummary::default()));
    }

    #[tokio::test]
    async fn test_skip_does_not_tally() {
        let mut uow = MockUnitOfWork::default();
        let mut trial = seed_trial(&mut uow).await;

        load_review_summaries(
            &mut uow,
            &test_owner(),
            None,
            slice::from_mut(&mut trial),
            ReviewSummaryRequest::Skip,
        )
        .await
        .unwrap();

        assert_eq!(trial.review_summary(), None);
        assert_eq!(uow.tally_count(), 0);
    }

    #[tokio::test]
    async fn test_claims_guest_reviews_of_the_browser_before_tallying() {
        let mut uow = MockUnitOfWork::default();
        let mut trial = seed_trial(&mut uow).await;
        let browser = BrowserId(Uuid::new_v4());
        let guest_review = TrialReview::new(trial.id().clone(), None, browser, 4);
        uow.trial_review_repository()
            .save(&guest_review)
            .await
            .unwrap();

        load_review_summaries(
            &mut uow,
            &test_owner(),
            Some(browser),
            slice::from_mut(&mut trial),
            ReviewSummaryRequest::Include,
        )
        .await
        .unwrap();

        let summary = trial.review_summary().unwrap();
        assert_eq!(summary.my_rating, Some(4));
        assert_eq!(summary.others_count, 0);
    }
}
