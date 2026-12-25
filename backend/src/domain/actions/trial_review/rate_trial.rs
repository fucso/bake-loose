use crate::domain::models::trial::Trial;
use crate::domain::models::trial_review::{Reviewer, TrialReview};
use crate::domain::validators::trial_review::{rating_validator, trial_status_validator};

pub use crate::domain::errors::trial_review_error::Error;

pub struct Command {
    pub reviewer: Reviewer,
    pub rating: u8,
}

pub fn validate(state: &Trial, command: &Command) -> Result<(), Error> {
    trial_status_validator::require_completed(state)?;
    rating_validator::validate_rating(command.rating)
}

pub fn run(state: &Trial, command: Command) -> Result<TrialReview, Error> {
    validate(state, &command)?;
    Ok(TrialReview::new(
        state.id().clone(),
        command.reviewer.user_id().cloned(),
        command.reviewer.browser_id(),
        command.rating,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::ProjectId;
    use crate::domain::models::trial_review::BrowserId;
    use crate::domain::models::user::UserId;
    use uuid::Uuid;

    fn command(rating: u8) -> Command {
        Command {
            reviewer: Reviewer::LoggedIn {
                user_id: UserId::new(),
                browser_id: BrowserId(Uuid::new_v4()),
            },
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
        let reviewer = cmd.reviewer.clone();

        let review = run(&trial, cmd).unwrap();

        assert_eq!(review.trial_id(), trial.id());
        assert_eq!(review.user_id(), reviewer.user_id());
        assert_eq!(review.rating(), 3);
    }

    #[test]
    fn test_guest_review_has_no_user() {
        let browser_id = BrowserId(Uuid::new_v4());
        let cmd = Command {
            reviewer: Reviewer::Guest { browser_id },
            rating: 4,
        };

        let review = run(&completed_trial(), cmd).unwrap();

        assert_eq!(review.user_id(), None);
        assert_eq!(review.browser_id(), &browser_id);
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
