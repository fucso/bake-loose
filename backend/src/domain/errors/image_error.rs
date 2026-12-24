#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    InvalidFormat,
    TooLarge,
    DimensionsTooLarge,
    ContainsLocation,
    LimitExceeded,
}
