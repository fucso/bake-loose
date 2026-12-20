pub mod add_parameter;
pub mod add_step;
pub mod complete_step;
pub mod complete_trial;
pub mod create_trial;
pub mod get_trial;
pub mod list_trials_by_project;
pub mod remove_parameter;
pub mod update_parameter;
pub mod update_step;
pub mod update_trial;

use crate::domain::models::trial::Trial;
use crate::ports::scope::trial_scope::TrialScope;
use crate::ports::trial_repository::TrialRepository;
use crate::ports::{RepositoryError, UnitOfWork};
use crate::use_case::rollback_on_error;

/// find した集約をそのまま返すため、write_scope だけで find すると
/// return_scope 分のレイヤーが空で返り GraphQL から黙って消える。
/// save は write_scope のままなので、戻り値用に読んだレイヤーが書き戻されることはない。
pub(crate) fn read_scope_for_write(
    write_scope: TrialScope,
    return_scope: TrialScope,
) -> TrialScope {
    write_scope.max(return_scope)
}

/// save() の判定前にリポジトリを drop しないと rollback() 内の `Arc::try_unwrap` が失敗し、
/// ROLLBACK が発行されない。ブロックで生存範囲を閉じる形をここに集約する。
pub(crate) async fn save_trial<U: UnitOfWork>(
    uow: &mut U,
    trial: &Trial,
    scope: TrialScope,
) -> Result<(), RepositoryError> {
    let save_result = {
        let repo = uow.trial_repository();
        repo.save(trial, scope).await
    };

    rollback_on_error(uow, save_result).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_scope_for_write_expands_to_return_scope() {
        assert_eq!(
            read_scope_for_write(TrialScope::Trial, TrialScope::Parameter),
            TrialScope::Parameter
        );
        assert_eq!(
            read_scope_for_write(TrialScope::Step, TrialScope::Parameter),
            TrialScope::Parameter
        );
    }

    #[test]
    fn test_read_scope_for_write_keeps_write_scope_when_return_scope_is_shallower() {
        assert_eq!(
            read_scope_for_write(TrialScope::Step, TrialScope::Trial),
            TrialScope::Step
        );
        assert_eq!(
            read_scope_for_write(TrialScope::Trial, TrialScope::Trial),
            TrialScope::Trial
        );
    }
}
