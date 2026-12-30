use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::models::user::UserId;

#[derive(Debug, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub firebase_uid: String,
    pub created_at: DateTime<Utc>,
}

impl From<UserRow> for UserId {
    fn from(row: UserRow) -> Self {
        UserId(row.id)
    }
}
