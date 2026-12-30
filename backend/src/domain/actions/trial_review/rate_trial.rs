use crate::domain::models::accessor::Accessor;
use crate::domain::models::trial::Trial;
use crate::domain::models::trial_review::TrialReview;
use crate::domain::validators::accessor::accessor_validator;
use crate::domain::validators::trial_review::{rating_validator, trial_status_validator};

pub use crate::domain::errors::trial_review_error::Error;

pub struct Command {
    pub accessor: Accessor,
    pub rating: u8,
}

pub fn validate(state: &Trial, command: &Command) -> Result<(), Error> {
    trial_status_validator::require_completed(state)?;
    accessor_validator::require_browser_id(&command.accessor).map_err(Error::Accessor)?;
    rating_validator::validate_rating(command.rating)
}

pub fn run(state: &Trial, command: Command) -> Result<TrialReview, Error> {
    validate(state, &command)?;
    let browser_id =
        accessor_validator::require_browser_id(&command.accessor).map_err(Error::Accessor)?;
    Ok(TrialReview::new(
        state.id().clone(),
        command.accessor.user_id().cloned(),
        browser_id,
        command.rating,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::errors::accessor_error;
    use crate::domain::models::accessor::BrowserId;
    use crate::domain::models::project::ProjectId;
    use crate::domain::models::user::User;
    use uuid::Uuid;

    fn command(rating: u8) -> Command {
        Command {
            accessor: Accessor::logged_in(User::new(), Some(BrowserId(Uuid::new_v4()))),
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
        let user_id = cmd.accessor.user_id().cloned();

        let review = run(&trial, cmd).unwrap();

        assert_eq!(review.trial_id(), trial.id());
        assert_eq!(review.user_id(), user_id.as_ref());
        assert_eq!(review.rating(), 3);
    }

    #[test]
    fn test_guest_review_has_no_user() {
        let browser_id = BrowserId(Uuid::new_v4());
        let cmd = Command {
            accessor: Accessor::guest(Some(browser_id)),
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

    #[test]
    fn test_returns_error_when_browser_id_missing() {
        let cmd = Command {
            accessor: Accessor::guest(None),
            rating: 3,
        };

        assert_eq!(
            run(&completed_trial(), cmd),
            Err(Error::Accessor(accessor_error::Error::MissingBrowserId))
        );
    }
}
