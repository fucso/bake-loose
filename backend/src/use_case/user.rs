pub mod ensure_user;

use crate::domain::models::user::User;
use crate::ports::user_repository::UserRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

/// 書き込みユースケースの保存はこのヘルパーを経由する（理由は `use_case::trial::save_trial` と同じ）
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
