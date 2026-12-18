//! 制約名からエンティティ名・フィールド名を復元する処理は、
//! スキーマ命名規約（`super::naming_conventions`）に依存する。

use crate::ports::error::RepositoryError;
use crate::repository::naming_conventions::{
    strip_index_suffix, strip_table_prefix, strip_table_prefix_opt, strip_unique_suffix,
    FOREIGN_KEY_COLUMN_SUFFIX, FOREIGN_KEY_SUFFIX, PRIMARY_KEY_SUFFIX,
};

const UNIQUE_VIOLATION: &str = "23505";

const FOREIGN_KEY_VIOLATION: &str = "23503";

const UNKNOWN: &str = "unknown";

/// `entity` は制約名の接頭辞除去にも使うため、複数形のテーブル名ではなく単数形で渡す
pub fn map_sqlx_error(error: sqlx::Error, entity: &str) -> RepositoryError {
    let sqlx::Error::Database(db_error) = &error else {
        return RepositoryError::Internal {
            message: error.to_string(),
        };
    };

    match db_error.code().as_deref() {
        Some(UNIQUE_VIOLATION) => RepositoryError::Conflict {
            entity: entity.to_string(),
            field: conflict_field(db_error.constraint(), entity),
        },
        Some(FOREIGN_KEY_VIOLATION) => foreign_key_violation(db_error.constraint(), entity),
        _ => RepositoryError::Internal {
            message: error.to_string(),
        },
    }
}

/// 例: `steps_trial_id_position_key` (entity: step) -> `trial_id_position`、`projects_pkey` -> `id`
fn conflict_field(constraint: Option<&str>, entity: &str) -> String {
    let Some(constraint) = constraint else {
        return UNKNOWN.to_string();
    };

    if constraint.ends_with(PRIMARY_KEY_SUFFIX) {
        return "id".to_string();
    }

    let field = strip_table_prefix(constraint, entity);
    // `_key` と `_idx` はどちらか一方だけ取り除く（両方だと `sort_idx` のような列名まで削る）
    let without_unique = strip_unique_suffix(field);
    let field = if without_unique.len() < field.len() {
        without_unique
    } else {
        strip_index_suffix(field)
    };

    if field.is_empty() {
        constraint.to_string()
    } else {
        field.to_string()
    }
}

/// 23503 は参照する側の INSERT/UPDATE（参照先なし -> `NotFound`）と
/// 参照される側の DELETE/UPDATE（まだ参照されている -> `StillReferenced`）の両方で上がる。
/// 制約名は参照する側のテーブル名で始まるため、entity の接頭辞との一致で向きを判別する。
/// 制約名が取れない場合は向きを判別できないので `NotFound` に倒す。
fn foreign_key_violation(constraint: Option<&str>, entity: &str) -> RepositoryError {
    let not_found = |referenced: &str| RepositoryError::NotFound {
        entity: referenced.to_string(),
        // PostgreSQL のエラーは欠落している行の値を構造化された形で返さないため特定しない
        id: UNKNOWN.to_string(),
    };

    let Some(constraint) = constraint else {
        return not_found(entity);
    };

    let Some(name) = constraint.strip_suffix(FOREIGN_KEY_SUFFIX) else {
        return not_found(entity);
    };

    // 接頭辞が一致しない = 自分が参照される側
    let Some(name) = strip_table_prefix_opt(name, entity) else {
        return RepositoryError::StillReferenced {
            entity: entity.to_string(),
            constraint: constraint.to_string(),
        };
    };

    let referenced = name.strip_suffix(FOREIGN_KEY_COLUMN_SUFFIX).unwrap_or(name);

    if referenced.is_empty() {
        not_found(entity)
    } else {
        not_found(referenced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::error::{DatabaseError, ErrorKind};
    use std::borrow::Cow;
    use std::error::Error as StdError;
    use std::fmt;

    /// PostgreSQL へ接続せず SQLSTATE と制約名の組み合わせだけを検証するための実装
    #[derive(Debug)]
    struct FakeDatabaseError {
        code: String,
        constraint: Option<String>,
    }

    impl fmt::Display for FakeDatabaseError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "fake database error ({})", self.code)
        }
    }

    impl StdError for FakeDatabaseError {}

    impl DatabaseError for FakeDatabaseError {
        fn message(&self) -> &str {
            "fake database error"
        }

        fn code(&self) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(&self.code))
        }

        fn constraint(&self) -> Option<&str> {
            self.constraint.as_deref()
        }

        fn as_error(&self) -> &(dyn StdError + Send + Sync + 'static) {
            self
        }

        fn as_error_mut(&mut self) -> &mut (dyn StdError + Send + Sync + 'static) {
            self
        }

        fn into_error(self: Box<Self>) -> Box<dyn StdError + Send + Sync + 'static> {
            self
        }

        fn kind(&self) -> ErrorKind {
            ErrorKind::Other
        }
    }

    fn db_error(code: &str, constraint: Option<&str>) -> sqlx::Error {
        sqlx::Error::Database(Box::new(FakeDatabaseError {
            code: code.to_string(),
            constraint: constraint.map(|c| c.to_string()),
        }))
    }

    #[test]
    fn test_unique_violation_maps_to_conflict_with_field_from_constraint() {
        let error = db_error(UNIQUE_VIOLATION, Some("steps_trial_id_position_key"));

        assert_eq!(
            map_sqlx_error(error, "step"),
            RepositoryError::Conflict {
                entity: "step".to_string(),
                field: "trial_id_position".to_string(),
            }
        );
    }

    #[test]
    fn test_unique_violation_on_unique_index_maps_to_conflict() {
        let error = db_error(UNIQUE_VIOLATION, Some("projects_name_idx"));

        assert_eq!(
            map_sqlx_error(error, "project"),
            RepositoryError::Conflict {
                entity: "project".to_string(),
                field: "name".to_string(),
            }
        );
    }

    /// 列名が `_idx` で終わる場合も、接尾辞は 1 つだけ取り除く
    #[test]
    fn test_unique_violation_keeps_column_name_ending_with_idx() {
        for constraint in ["widgets_sort_idx_key", "widgets_sort_idx_idx"] {
            let error = db_error(UNIQUE_VIOLATION, Some(constraint));

            assert_eq!(
                map_sqlx_error(error, "widget"),
                RepositoryError::Conflict {
                    entity: "widget".to_string(),
                    field: "sort_idx".to_string(),
                },
                "{constraint}"
            );
        }
    }

    #[test]
    fn test_unique_violation_on_primary_key_maps_to_id_field() {
        let error = db_error(UNIQUE_VIOLATION, Some("projects_pkey"));

        assert_eq!(
            map_sqlx_error(error, "project"),
            RepositoryError::Conflict {
                entity: "project".to_string(),
                field: "id".to_string(),
            }
        );
    }

    #[test]
    fn test_unique_violation_with_unknown_constraint_keeps_constraint_name() {
        let error = db_error(UNIQUE_VIOLATION, Some("legacy_constraint"));

        assert_eq!(
            map_sqlx_error(error, "project"),
            RepositoryError::Conflict {
                entity: "project".to_string(),
                field: "legacy_constraint".to_string(),
            }
        );
    }

    #[test]
    fn test_unique_violation_without_constraint_falls_back_to_unknown() {
        let error = db_error(UNIQUE_VIOLATION, None);

        assert_eq!(
            map_sqlx_error(error, "trial"),
            RepositoryError::Conflict {
                entity: "trial".to_string(),
                field: "unknown".to_string(),
            }
        );
    }

    #[test]
    fn test_foreign_key_violation_maps_to_not_found_of_referenced_entity() {
        let error = db_error(FOREIGN_KEY_VIOLATION, Some("trials_project_id_fkey"));

        assert_eq!(
            map_sqlx_error(error, "trial"),
            RepositoryError::NotFound {
                entity: "project".to_string(),
                id: "unknown".to_string(),
            }
        );
    }

    #[test]
    fn test_foreign_key_violation_on_step_maps_to_trial_not_found() {
        let error = db_error(FOREIGN_KEY_VIOLATION, Some("steps_trial_id_fkey"));

        assert_eq!(
            map_sqlx_error(error, "step"),
            RepositoryError::NotFound {
                entity: "trial".to_string(),
                id: "unknown".to_string(),
            }
        );
    }

    /// 参照される側の 23503 は NotFound でも Conflict でもなく StillReferenced になる（リトライしても解消しない）
    #[test]
    fn test_foreign_key_violation_from_referenced_side_maps_to_still_referenced() {
        let error = db_error(FOREIGN_KEY_VIOLATION, Some("trials_project_id_fkey"));

        assert_eq!(
            map_sqlx_error(error, "project"),
            RepositoryError::StillReferenced {
                entity: "project".to_string(),
                constraint: "trials_project_id_fkey".to_string(),
            }
        );
    }

    /// 同じ `steps_trial_id_fkey` でも entity が `step` なら NotFound、`trial` なら StillReferenced
    #[test]
    fn test_foreign_key_violation_direction_depends_on_calling_entity() {
        let from_referencing_side = db_error(FOREIGN_KEY_VIOLATION, Some("steps_trial_id_fkey"));
        assert_eq!(
            map_sqlx_error(from_referencing_side, "step"),
            RepositoryError::NotFound {
                entity: "trial".to_string(),
                id: "unknown".to_string(),
            }
        );

        let from_referenced_side = db_error(FOREIGN_KEY_VIOLATION, Some("steps_trial_id_fkey"));
        assert_eq!(
            map_sqlx_error(from_referenced_side, "trial"),
            RepositoryError::StillReferenced {
                entity: "trial".to_string(),
                constraint: "steps_trial_id_fkey".to_string(),
            }
        );
    }

    /// 単数形の接頭辞には一致させない。`step_notes_step_id_fkey` を entity `step` で踏んでも
    /// `notes_step` の NotFound ではなく StillReferenced になる
    #[test]
    fn test_foreign_key_violation_does_not_match_singular_table_prefix() {
        let error = db_error(FOREIGN_KEY_VIOLATION, Some("step_notes_step_id_fkey"));

        assert_eq!(
            map_sqlx_error(error, "step"),
            RepositoryError::StillReferenced {
                entity: "step".to_string(),
                constraint: "step_notes_step_id_fkey".to_string(),
            }
        );
    }

    #[test]
    fn test_foreign_key_violation_without_constraint_falls_back_to_entity() {
        let error = db_error(FOREIGN_KEY_VIOLATION, None);

        assert_eq!(
            map_sqlx_error(error, "parameter"),
            RepositoryError::NotFound {
                entity: "parameter".to_string(),
                id: "unknown".to_string(),
            }
        );
    }

    #[test]
    fn test_other_sqlstate_maps_to_internal() {
        let error = db_error("42P01", None);
        let message = error.to_string();

        assert_eq!(
            map_sqlx_error(error, "trial"),
            RepositoryError::Internal { message }
        );
    }

    #[test]
    fn test_non_database_error_maps_to_internal() {
        let error = sqlx::Error::RowNotFound;
        let message = error.to_string();

        assert_eq!(
            map_sqlx_error(error, "trial"),
            RepositoryError::Internal { message }
        );
    }
}
