use crate::domain::models::user::UserId;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_firebase_uid(
        &self,
        firebase_uid: &str,
    ) -> Result<Option<UserId>, RepositoryError>;

    /// 同じ Firebase のユーザー ID の保存が同時に走っても 1 件しかできず、後から来た保存は何もしない
    async fn save_if_absent(
        &self,
        user_id: &UserId,
        firebase_uid: &str,
    ) -> Result<(), RepositoryError>;
}
