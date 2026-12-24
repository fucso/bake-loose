use crate::domain::errors::trial_error::Error;
use crate::domain::models::trial::Trial;

/// Trial を完了にできるのは、Step が 1 件以上あり、すべて完了しているときだけ。
pub fn require_all_steps_completed(trial: &Trial) -> Result<(), Error> {
    if trial.steps().is_empty() {
        return Err(Error::TrialHasNoSteps);
    }
    if trial.steps().iter().any(|step| !step.is_completed()) {
        return Err(Error::TrialHasIncompleteSteps);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::project::ProjectId;
    use crate::domain::models::step::Step;

    fn trial_with_steps(completed: &[bool]) -> Trial {
        let mut trial = Trial::new(ProjectId::new(), None, None);
        for (i, done) in completed.iter().enumerate() {
            let mut step = Step::new(trial.id().clone(), format!("工程{i}"), i as i16, None);
            if *done {
                let _ = step.complete(None);
            }
            trial.add_step(step);
        }
        trial
    }

    #[test]
    fn test_err_when_no_steps() {
        let trial = trial_with_steps(&[]);
        assert_eq!(
            require_all_steps_completed(&trial),
            Err(Error::TrialHasNoSteps)
        );
    }

    #[test]
    fn test_err_when_some_step_incomplete() {
        let trial = trial_with_steps(&[true, false]);
        assert_eq!(
            require_all_steps_completed(&trial),
            Err(Error::TrialHasIncompleteSteps)
        );
    }

    #[test]
    fn test_ok_when_all_steps_completed() {
        let trial = trial_with_steps(&[true, true]);
        assert_eq!(require_all_steps_completed(&trial), Ok(()));
    }
}
