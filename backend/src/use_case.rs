pub mod project;
pub mod shared_trial;
pub mod trial;
pub mod trial_review;
pub mod user;

#[cfg(test)]
pub mod test;

use crate::ports::UnitOfWork;

/// ロールバック失敗時のログ方針をここ 1 箇所に集約する。
pub(crate) async fn rollback_on_error<U: UnitOfWork, E>(
    uow: &mut U,
    result: Result<(), E>,
) -> Result<(), E> {
    if let Err(error) = result {
        if let Err(rollback_error) = uow.rollback().await {
            log::error!("rollback failed: {:?}", rollback_error);
        }
        return Err(error);
    }

    Ok(())
}
