use crate::domain::models::trial::Trial;
use crate::domain::timezone::JstDateTime;
use crate::domain::validators::trial::{trial_completion_validator, trial_status_validator};

pub use crate::domain::errors::trial_error::Error;

pub struct Command {
    pub completed_at: Option<JstDateTime>,
}

pub fn validate(state: &Trial, _command: &Command) -> Result<(), Error> {
    trial_status_validator::require_in_progress(state)?;
    trial_completion_validator::require_all_steps_completed(state)?;
    Ok(())
}

pub fn execute(mut state: Trial, command: Command) -> Trial {
    state.complete(command.completed_at);
    state
}

pub fn run(state: Trial, command: Command) -> Result<Trial, Error> {
    validate(&state, &command)?;
    Ok(execute(state, command))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::ProjectId;
    use crate::domain::models::step::Step;
    use crate::domain::models::trial::TrialStatus;

    fn trial_with_completed_step() -> Trial {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        let mut step = Step::new(trial.id().clone(), "こね".to_string(), 0, None);
        let _ = step.complete(None);
        trial.add_step(step);
        trial
    }

    #[test]
    fn test_complete_trial_success() {
        let trial = trial_with_completed_step();
        let result = run(trial, Command { completed_at: None });
        assert!(result.is_ok());
        assert_eq!(result.unwrap().status(), &TrialStatus::Completed);
    }

    #[test]
    fn test_complete_trial_uses_specified_completed_at() {
        let trial = trial_with_completed_step();
        let completed_at = JstDateTime::now();

        let result = run(
            trial,
            Command {
                completed_at: Some(completed_at),
            },
        );

        assert_eq!(result.unwrap().completed_at(), Some(&completed_at));
    }

    #[test]
    fn test_complete_trial_defaults_completed_at_to_now_when_unspecified() {
        let trial = trial_with_completed_step();

        let result = run(trial, Command { completed_at: None });

        assert!(result.unwrap().completed_at().is_some());
    }

    #[test]
    fn test_returns_error_when_already_completed() {
        let mut trial = trial_with_completed_step();
        trial.complete(None);

        let result = run(trial, Command { completed_at: None });
        assert_eq!(result, Err(Error::TrialAlreadyCompleted));
    }

    #[test]
    fn test_returns_error_when_no_steps() {
        let trial = Trial::new(ProjectId::new(), None, None);

        let result = run(trial, Command { completed_at: None });
        assert_eq!(result, Err(Error::TrialHasNoSteps));
    }

    #[test]
    fn test_returns_error_when_step_incomplete() {
        let mut trial = trial_with_completed_step();
        trial.add_step(Step::new(trial.id().clone(), "発酵".to_string(), 1, None));

        let result = run(trial, Command { completed_at: None });
        assert_eq!(result, Err(Error::TrialHasIncompleteSteps));
    }
}
