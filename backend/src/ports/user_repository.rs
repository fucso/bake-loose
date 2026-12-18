//! UserRepository トレイト

use crate::domain::models::user::User;
use crate::ports::error::RepositoryError;

#[async_trait::async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_firebase_uid(
        &self,
        firebase_uid: &str,
    ) -> Result<Option<User>, RepositoryError>;

    /// 同じ Firebase のユーザー ID のユーザーがまだいない場合だけ保存する
    ///
    /// 同じ ID の保存が同時に走っても、ユーザーは 1 件しかできない（後から来た保存は何もしない）。
    async fn save_if_absent(&self, user: &User) -> Result<(), RepositoryError>;
}
