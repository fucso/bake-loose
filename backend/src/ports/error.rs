#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepositoryError {
    NotFound { entity: String, id: String },
    Conflict { entity: String, field: String },
    StillReferenced { entity: String, constraint: String },
    Connection,
    Internal { message: String },
}
