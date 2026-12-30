#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NotLoggedIn,
    MissingBrowserId,
}
