use std::collections::HashMap;

use crate::domain::models::trial::TrialId;
use crate::domain::models::trial_review::{ReviewSummary, ReviewTally};
use crate::domain::models::user::UserId;
use crate::ports::trial_review_repository::TrialReviewRepository;
use crate::ports::UnitOfWork;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Infrastructure(String),
}

/// Trial の件数によらず 1 回の問い合わせで集計する。レビューのない Trial も空の集計として返す
pub async fn execute<U: UnitOfWork>(
    uow: &mut U,
    owner_id: &UserId,
    trial_ids: &[TrialId],
) -> Result<HashMap<TrialId, ReviewSummary>, Error> {
    let mut tallies = uow
        .trial_review_repository()
        .tally_by_trials(trial_ids, owner_id)
        .await
        .map_err(|e| Error::Infrastructure(format!("{:?}", e)))?;

    Ok(trial_ids
        .iter()
        .map(|id| {
            let tally: ReviewTally = tallies.remove(id).unwrap_or_default();
            (id.clone(), ReviewSummary::from_tally(tally))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::trial::Trial;
    use crate::domain::models::trial_review::{BrowserId, TrialReview};
    use crate::ports::TrialRepository;
    use crate::use_case::test::{test_owner, MockUnitOfWork};
    use uuid::Uuid;

    async fn seed_trial(uow: &mut MockUnitOfWork) -> TrialId {
        let project_id = uow.seed_project(&test_owner()).await;
        let mut trial = Trial::new(project_id, None, None);
        trial.complete(None);
        let id = trial.id().clone();
        uow.trial_repository().save(&trial).await.unwrap();
        id
    }

    async fn review(uow: &mut MockUnitOfWork, trial: &TrialId, user: Option<UserId>, rating: u8) {
        let review = TrialReview::new(trial.clone(), user, BrowserId(Uuid::new_v4()), rating);
        uow.trial_review_repository().save(&review).await.unwrap();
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

        let summaries = execute(&mut uow, &test_owner(), std::slice::from_ref(&trial))
            .await
            .unwrap();

        assert_eq!(summaries[&trial].my_rating, Some(5));
        assert_eq!(summaries[&trial].others_count, 4);
        assert_eq!(summaries[&trial].weighted_average, Some(22.0 / 6.0));
    }

    #[tokio::test]
    async fn test_trial_without_reviews_has_empty_summary() {
        let mut uow = MockUnitOfWork::default();
        let trial = seed_trial(&mut uow).await;

        let summaries = execute(&mut uow, &test_owner(), std::slice::from_ref(&trial))
            .await
            .unwrap();

        assert_eq!(summaries[&trial], ReviewSummary::default());
    }
}
