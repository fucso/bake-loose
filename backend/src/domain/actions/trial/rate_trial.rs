use crate::domain::models::trial::Trial;
use crate::domain::models::trial_review::{BrowserId, TrialReview};
use crate::domain::models::user::UserId;
use crate::domain::validators::trial::{rating_validator, trial_status_validator};

pub use crate::domain::errors::trial_error::Error;

pub struct Command {
    pub reviewer_id: UserId,
    pub browser_id: BrowserId,
    pub rating: i32,
}

pub fn validate(state: &Trial, command: &Command) -> Result<u8, Error> {
    trial_status_validator::require_completed(state)?;
    rating_validator::validate_rating(command.rating)
}

pub fn run(state: &Trial, command: Command) -> Result<TrialReview, Error> {
    let rating = validate(state, &command)?;
    Ok(TrialReview::new(
        state.id().clone(),
        Some(command.reviewer_id),
        command.browser_id,
        rating,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::ProjectId;
    use uuid::Uuid;

    fn command(rating: i32) -> Command {
        Command {
            reviewer_id: UserId::new(),
            browser_id: BrowserId(Uuid::new_v4()),
            rating,
        }
    }

    fn completed_trial() -> Trial {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        trial.complete(None);
        trial
    }

    #[test]
    fn test_creates_review_for_completed_trial() {
        let trial = completed_trial();
        let cmd = command(3);
        let reviewer = cmd.reviewer_id.clone();

        let review = run(&trial, cmd).unwrap();

        assert_eq!(review.trial_id(), trial.id());
        assert_eq!(review.user_id(), Some(&reviewer));
        assert_eq!(review.rating(), 3);
    }

    #[test]
    fn test_returns_error_when_trial_not_completed() {
        let trial = Trial::new(ProjectId::new(), None, None);
        assert_eq!(run(&trial, command(3)), Err(Error::TrialNotCompleted));
    }

    #[test]
    fn test_returns_error_when_rating_out_of_range() {
        assert_eq!(
            run(&completed_trial(), command(6)),
            Err(Error::RatingOutOfRange)
        );
    }
}
