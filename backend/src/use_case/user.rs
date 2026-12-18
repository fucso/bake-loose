//! User ユースケース
//!
//! ユーザー関連のユースケースを集約する。

pub mod ensure_user;

use crate::domain::models::user::User;
use crate::ports::user_repository::UserRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

/// 開始済みトランザクション内で、まだいなければ User を保存し、失敗時はロールバックする
///
/// 書き込みユースケースの「永続化」は必ずこのヘルパーを経由すること。
/// 理由と背景は `use_case::trial::save_trial` と同一。
pub(crate) async fn save_user_if_absent<U: UnitOfWork>(
    uow: &mut U,
    user: &User,
) -> Result<(), RepositoryError> {
    let save_result = {
        let repo = uow.user_repository();
        repo.save_if_absent(user).await
    };

    rollback_on_error(uow, save_result).await
}
