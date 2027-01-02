use crate::domain::errors::accessor_error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Accessor(accessor_error::Error),
    TrialNotCompleted,
    RatingOutOfRange,
}
