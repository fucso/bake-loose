//! Trial 関連のユースケースエラー -> GraphQL エラー変換

use async_graphql::ErrorExtensions;

use crate::domain::errors::trial_error;
use crate::presentation::graphql::error::common::{conflict_error, GraphQLError, UserFacingError};
use crate::use_case::trial::{
    add_parameter, add_step, complete_step, complete_trial, create_trial, get_trial,
    list_trials_by_project, remove_parameter, update_parameter, update_step, update_trial,
};

/// Infrastructure エラーをログに残しつつ共通の内部エラーへ変換する
///
/// 複数のユースケースエラーで同一の変換ロジックを繰り返さないための共通部品。
fn internal_error(e: &str) -> GraphQLError {
    log::error!("Infrastructure error: {}", e);
    GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
}

fn validation_error(message: impl Into<String>) -> GraphQLError {
    GraphQLError::new(message, "VALIDATION_ERROR")
}

/// 「指定されたTrialが見つかりません」エラー
///
/// 複数のユースケースエラーで同一のメッセージ・コードを繰り返さないための共通部品。
fn trial_not_found() -> GraphQLError {
    GraphQLError::new("指定されたTrialが見つかりません", "NOT_FOUND")
}

/// 「指定されたStepが見つかりません」エラー
fn step_not_found() -> GraphQLError {
    GraphQLError::new("指定されたStepが見つかりません", "NOT_FOUND")
}

/// 「指定されたParameterが見つかりません」エラー
fn parameter_not_found() -> GraphQLError {
    GraphQLError::new("指定されたParameterが見つかりません", "NOT_FOUND")
}

/// 「指定されたProjectが見つかりません」エラー
fn project_not_found() -> GraphQLError {
    GraphQLError::new("指定されたProjectが見つかりません", "NOT_FOUND")
}

/// 外部キー違反で見つからなかった参照先を、エンティティ名に応じたメッセージへ振り分ける
///
/// 参照先は Trial とは限らず、例えば `parameters_step_id_fkey` の違反なら Step が
/// 並行して削除されている。一律に Trial のメッセージを返すと、
/// 実際に消えたのは Step なのに「Trialが見つかりません」と誤って案内してしまう。
///
/// 全ユースケースで同じ振り分けを繰り返さないよう、ここに集約する。
/// 未知のエンティティ名は内部名を露出させないため汎用メッセージへ倒す。
fn reference_not_found(entity: &str) -> GraphQLError {
    match entity {
        "trial" => trial_not_found(),
        "step" => step_not_found(),
        "parameter" => parameter_not_found(),
        "project" => project_not_found(),
        _ => GraphQLError::new("指定されたデータが見つかりません", "NOT_FOUND"),
    }
}

/// trial ドメインエラーの変換は variant ごとにここで一度だけ定義する
///
/// ワイルドカードを置かないことで、variant を追加したときに変換漏れがコンパイルエラーになる。
/// 各ユースケースエラーの変換は `Domain(e) => e.to_user_facing()` で委譲する。
impl UserFacingError for trial_error::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            trial_error::Error::TrialAlreadyCompleted => {
                validation_error("Trialは既に完了しています")
            }
            trial_error::Error::StepNotFound => step_not_found(),
            trial_error::Error::StepAlreadyCompleted => {
                validation_error("Stepは既に完了しています")
            }
            trial_error::Error::ParameterNotFound => parameter_not_found(),
            trial_error::Error::ParameterContentTypeMismatch => {
                validation_error("Parameterの種類は変更できません")
            }
            trial_error::Error::EmptyStepName => validation_error("Step名を入力してください"),
            trial_error::Error::StepNameTooLong { max, .. } => {
                validation_error(format!("Step名は{}文字以内で入力してください", max))
            }
            trial_error::Error::EmptyTrialName => validation_error("Trial名を入力してください"),
            trial_error::Error::TrialNameTooLong { max, .. } => {
                validation_error(format!("Trial名は{}文字以内で入力してください", max))
            }
            trial_error::Error::NegativeDurationValue => {
                validation_error("時間は0以上で入力してください")
            }
            trial_error::Error::EmptyQuantityUnit => validation_error("単位を入力してください"),
            trial_error::Error::NonPositiveQuantityAmount => {
                validation_error("数値は0より大きい値を入力してください")
            }
        }
    }
}

impl UserFacingError for create_trial::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            create_trial::Error::ProjectNotFound => project_not_found(),
            create_trial::Error::Domain(e) => e.to_user_facing(),
            create_trial::Error::Conflict { entity, field } => conflict_error(entity, field),
            create_trial::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<create_trial::Error> for async_graphql::Error {
    fn from(e: create_trial::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for update_trial::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            update_trial::Error::NotFound => trial_not_found(),
            update_trial::Error::Domain(e) => e.to_user_facing(),
            update_trial::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            update_trial::Error::Conflict { entity, field } => conflict_error(entity, field),
            update_trial::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<update_trial::Error> for async_graphql::Error {
    fn from(e: update_trial::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for complete_trial::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            complete_trial::Error::NotFound => trial_not_found(),
            complete_trial::Error::Domain(e) => e.to_user_facing(),
            complete_trial::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            complete_trial::Error::Conflict { entity, field } => conflict_error(entity, field),
            complete_trial::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<complete_trial::Error> for async_graphql::Error {
    fn from(e: complete_trial::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for add_step::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            add_step::Error::NotFound => trial_not_found(),
            add_step::Error::Domain(e) => e.to_user_facing(),
            add_step::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            add_step::Error::Conflict { entity, field } => conflict_error(entity, field),
            add_step::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<add_step::Error> for async_graphql::Error {
    fn from(e: add_step::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for update_step::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            update_step::Error::NotFound => trial_not_found(),
            update_step::Error::Domain(e) => e.to_user_facing(),
            update_step::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            update_step::Error::Conflict { entity, field } => conflict_error(entity, field),
            update_step::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<update_step::Error> for async_graphql::Error {
    fn from(e: update_step::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for add_parameter::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            add_parameter::Error::NotFound => trial_not_found(),
            add_parameter::Error::Domain(e) => e.to_user_facing(),
            add_parameter::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            add_parameter::Error::Conflict { entity, field } => conflict_error(entity, field),
            add_parameter::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<add_parameter::Error> for async_graphql::Error {
    fn from(e: add_parameter::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for remove_parameter::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            remove_parameter::Error::NotFound => trial_not_found(),
            remove_parameter::Error::Domain(e) => e.to_user_facing(),
            remove_parameter::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            remove_parameter::Error::Conflict { entity, field } => conflict_error(entity, field),
            remove_parameter::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<remove_parameter::Error> for async_graphql::Error {
    fn from(e: remove_parameter::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for update_parameter::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            update_parameter::Error::NotFound => trial_not_found(),
            update_parameter::Error::Domain(e) => e.to_user_facing(),
            update_parameter::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            update_parameter::Error::Conflict { entity, field } => conflict_error(entity, field),
            update_parameter::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<update_parameter::Error> for async_graphql::Error {
    fn from(e: update_parameter::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for complete_step::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            complete_step::Error::NotFound => trial_not_found(),
            complete_step::Error::Domain(e) => e.to_user_facing(),
            complete_step::Error::ReferenceNotFound { entity } => reference_not_found(entity),
            complete_step::Error::Conflict { entity, field } => conflict_error(entity, field),
            complete_step::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<complete_step::Error> for async_graphql::Error {
    fn from(e: complete_step::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for get_trial::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            get_trial::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<get_trial::Error> for async_graphql::Error {
    fn from(e: get_trial::Error) -> Self {
        e.to_user_facing().extend()
    }
}

impl UserFacingError for list_trials_by_project::Error {
    fn to_user_facing(&self) -> GraphQLError {
        match self {
            list_trials_by_project::Error::Infrastructure(e) => internal_error(e),
        }
    }
}

impl From<list_trials_by_project::Error> for async_graphql::Error {
    fn from(e: list_trials_by_project::Error) -> Self {
        e.to_user_facing().extend()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conflict(entity: &str, field: &str) -> (String, String) {
        (entity.to_string(), field.to_string())
    }

    /// 競合エラーは CONFLICT コードでユーザーにリトライを促す
    ///
    /// 制約の詳細（entity / field）はユーザー向けメッセージには出さず、ログにのみ残す。
    #[test]
    fn test_conflict_maps_to_conflict_code() {
        let expected =
            GraphQLError::new("他の操作と競合しました。もう一度お試しください", "CONFLICT");

        let (entity, field) = conflict("step", "trial_id_position");

        assert_eq!(
            add_step::Error::Conflict {
                entity: entity.clone(),
                field: field.clone()
            }
            .to_user_facing(),
            expected
        );
        assert_eq!(
            create_trial::Error::Conflict {
                entity: entity.clone(),
                field: field.clone()
            }
            .to_user_facing(),
            expected
        );
        assert_eq!(
            update_step::Error::Conflict {
                entity: entity.clone(),
                field: field.clone()
            }
            .to_user_facing(),
            expected
        );
        assert_eq!(
            add_parameter::Error::Conflict { entity, field }.to_user_facing(),
            expected
        );
    }

    /// 外部キー違反で消えたのが Step なら Step のメッセージを返す
    ///
    /// 以前は RepositoryError::NotFound のエンティティ名を捨てて一律
    /// `trial_not_found()` を返していたため、`parameters_step_id_fkey` 違反でも
    /// 「指定されたTrialが見つかりません」と誤って案内していた。
    #[test]
    fn test_reference_not_found_for_step_returns_step_message() {
        let error = add_parameter::Error::ReferenceNotFound {
            entity: "step".to_string(),
        }
        .to_user_facing();

        assert_eq!(
            error,
            GraphQLError::new("指定されたStepが見つかりません", "NOT_FOUND")
        );
    }

    /// 参照先のエンティティ名ごとに対応するメッセージへ振り分ける
    #[test]
    fn test_reference_not_found_dispatches_by_entity() {
        assert_eq!(
            reference_not_found("trial"),
            GraphQLError::new("指定されたTrialが見つかりません", "NOT_FOUND")
        );
        assert_eq!(
            reference_not_found("step"),
            GraphQLError::new("指定されたStepが見つかりません", "NOT_FOUND")
        );
        assert_eq!(
            reference_not_found("parameter"),
            GraphQLError::new("指定されたParameterが見つかりません", "NOT_FOUND")
        );
        assert_eq!(
            reference_not_found("project"),
            GraphQLError::new("指定されたProjectが見つかりません", "NOT_FOUND")
        );
    }

    /// 未知のエンティティ名は内部名を露出させず汎用メッセージに倒す
    #[test]
    fn test_reference_not_found_falls_back_to_generic_message() {
        assert_eq!(
            reference_not_found("feedback"),
            GraphQLError::new("指定されたデータが見つかりません", "NOT_FOUND")
        );
    }

    /// 集約ルートが見つからない NotFound は従来どおり Trial のメッセージ
    #[test]
    fn test_not_found_still_maps_to_trial_message() {
        assert_eq!(
            add_parameter::Error::NotFound.to_user_facing(),
            GraphQLError::new("指定されたTrialが見つかりません", "NOT_FOUND")
        );
    }

    /// ドメインエラーはどのユースケースから返っても同じメッセージ・コードに変換される
    #[test]
    fn test_domain_error_maps_to_same_message_regardless_of_use_case() {
        let expected = GraphQLError::new("Trialは既に完了しています", "VALIDATION_ERROR");

        assert_eq!(
            add_step::Error::Domain(trial_error::Error::TrialAlreadyCompleted).to_user_facing(),
            expected
        );
        assert_eq!(
            update_parameter::Error::Domain(trial_error::Error::TrialAlreadyCompleted)
                .to_user_facing(),
            expected
        );
        assert_eq!(
            remove_parameter::Error::Domain(trial_error::Error::StepAlreadyCompleted)
                .to_user_facing(),
            GraphQLError::new("Stepは既に完了しています", "VALIDATION_ERROR")
        );
    }

    /// NotFound 系のドメインエラーは NOT_FOUND コードになる
    #[test]
    fn test_domain_not_found_errors_map_to_not_found_code() {
        assert_eq!(
            update_step::Error::Domain(trial_error::Error::StepNotFound).to_user_facing(),
            GraphQLError::new("指定されたStepが見つかりません", "NOT_FOUND")
        );
        assert_eq!(
            remove_parameter::Error::Domain(trial_error::Error::ParameterNotFound).to_user_facing(),
            GraphQLError::new("指定されたParameterが見つかりません", "NOT_FOUND")
        );
    }

    /// Infrastructure エラーは従来どおり INTERNAL_ERROR のまま
    #[test]
    fn test_infrastructure_still_maps_to_internal_error() {
        assert_eq!(
            add_step::Error::Infrastructure("boom".to_string()).to_user_facing(),
            GraphQLError::new("内部エラーが発生しました", "INTERNAL_ERROR")
        );
    }
}
