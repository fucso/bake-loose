use crate::domain::errors::trial_error::Error;
use crate::domain::models::trial::{Trial, TrialStatus};

pub fn require_in_progress(trial: &Trial) -> Result<(), Error> {
    if trial.status() == &TrialStatus::Completed {
        return Err(Error::TrialAlreadyCompleted);
    }
    Ok(())
}

pub fn require_completed(trial: &Trial) -> Result<(), Error> {
    if trial.status() != &TrialStatus::Completed {
        return Err(Error::TrialNotCompleted);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::ProjectId;

    #[test]
    fn test_require_in_progress_ok_when_in_progress() {
        let trial = Trial::new(ProjectId::new(), None, None);
        assert_eq!(require_in_progress(&trial), Ok(()));
    }

    #[test]
    fn test_require_in_progress_err_when_completed() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        trial.complete(None);
        assert_eq!(
            require_in_progress(&trial),
            Err(Error::TrialAlreadyCompleted)
        );
    }

    #[test]
    fn test_require_completed_ok_when_completed() {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        trial.complete(None);
        assert_eq!(require_completed(&trial), Ok(()));
    }

    #[test]
    fn test_require_completed_err_when_in_progress() {
        let trial = Trial::new(ProjectId::new(), None, None);
        assert_eq!(require_completed(&trial), Err(Error::TrialNotCompleted));
    }
}
