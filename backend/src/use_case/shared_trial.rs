use crate::domain::errors::accessor_error;
pub mod rate_shared_trial;
pub mod view_shared_trial;

use crate::domain::errors::trial_review_error;
use crate::domain::models::trial::{Trial, TrialId, TrialStatus};
use crate::domain::models::trial_review::ReviewerStanding;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};

#[derive(Debug, Clone, PartialEq)]
pub struct SharedTrialView {
    pub trial: Trial,
    pub standing: ReviewerStanding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    NotFound,
    Domain(trial_review_error::Error),
    LoginRequired,
    Conflict { entity: String, field: String },
    Infrastructure(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::NotFound { .. } => Error::NotFound,
            RepositoryError::Conflict { entity, field } => Error::Conflict { entity, field },
            other => Error::Infrastructure(format!("{:?}", other)),
        }
    }
}

pub(crate) async fn find_completed<U: UnitOfWork>(
    uow: &mut U,
    trial_id: &TrialId,
) -> Result<Trial, Error> {
    let trial = uow
        .trial_repository()
        .find_for_sharing(trial_id)
        .await?
        .ok_or(Error::NotFound)?;
    match trial.status() {
        TrialStatus::Completed => Ok(trial),
        TrialStatus::InProgress => Err(Error::NotFound),
    }
}
