//! UserRow DBモデル

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::models::user::{User, UserId};

#[derive(Debug, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub firebase_uid: String,
    pub created_at: DateTime<Utc>,
}

impl From<UserRow> for User {
    fn from(row: UserRow) -> Self {
        User::from_raw(UserId(row.id), row.firebase_uid)
    }
}
