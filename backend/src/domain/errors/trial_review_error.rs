#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TrialNotCompleted,
    RatingOutOfRange,
}
