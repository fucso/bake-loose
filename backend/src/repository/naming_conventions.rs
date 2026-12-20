//! 制約名・インデックス名は PostgreSQL のデフォルト名を使うというスキーマ命名規約
//! （`.claude/rules/backend/repository.md`）を表す。
//! 規約から外れてもコンパイルは通るが、`map_sqlx_error` のエラー分類だけが静かに劣化する。

pub(crate) const INDEX_SUFFIX: &str = "_idx";

pub(crate) const PRIMARY_KEY_SUFFIX: &str = "_pkey";

pub(crate) const UNIQUE_CONSTRAINT_SUFFIX: &str = "_key";

pub(crate) const FOREIGN_KEY_SUFFIX: &str = "_fkey";

/// 外部キーのカラム名は `{参照先テーブルの単数形}_id`
pub(crate) const FOREIGN_KEY_COLUMN_SUFFIX: &str = "_id";

pub(crate) fn table_prefix(entity: &str) -> String {
    format!("{entity}s_")
}

/// 複数形の接頭辞（`steps_`）のみを対象とする。単数形（`step_`）も許容すると、
/// 別テーブルの `step_notes_step_id_fkey` が `step` に誤一致して `notes_step` を導いてしまう
pub(crate) fn strip_table_prefix_opt<'a>(name: &'a str, entity: &str) -> Option<&'a str> {
    name.strip_prefix(table_prefix(entity).as_str())
}

pub(crate) fn strip_table_prefix<'a>(name: &'a str, entity: &str) -> &'a str {
    strip_table_prefix_opt(name, entity).unwrap_or(name)
}

pub(crate) fn strip_index_suffix(name: &str) -> &str {
    name.strip_suffix(INDEX_SUFFIX).unwrap_or(name)
}

pub(crate) fn strip_unique_suffix(name: &str) -> &str {
    name.strip_suffix(UNIQUE_CONSTRAINT_SUFFIX).unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_table_prefix_is_plural() {
        assert_eq!(table_prefix("step"), "steps_");
        assert_eq!(table_prefix("project"), "projects_");
        assert_eq!(table_prefix("parameter"), "parameters_");
    }

    #[test]
    fn test_strip_table_prefix_removes_plural_prefix() {
        assert_eq!(
            strip_table_prefix_opt("steps_trial_id_position", "step"),
            Some("trial_id_position")
        );
        assert_eq!(
            strip_table_prefix("trials_project_id", "trial"),
            "project_id"
        );
    }

    /// 単数形の接頭辞（`step_`）は取り除かない（`step_notes_step_id_fkey` の誤一致を防ぐ）
    #[test]
    fn test_strip_table_prefix_does_not_match_singular_prefix() {
        assert_eq!(strip_table_prefix_opt("step_notes_step_id", "step"), None);
        assert_eq!(
            strip_table_prefix("step_notes_step_id", "step"),
            "step_notes_step_id"
        );
    }

    #[test]
    fn test_strip_table_prefix_returns_none_for_other_table() {
        assert_eq!(strip_table_prefix_opt("trials_project_id", "project"), None);
    }

    #[test]
    fn test_strip_index_suffix_removes_index_suffix() {
        assert_eq!(strip_index_suffix("projects_name_idx"), "projects_name");
        assert_eq!(strip_index_suffix("projects_pkey"), "projects_pkey");
    }

    #[test]
    fn test_strip_unique_suffix_removes_unique_suffix() {
        assert_eq!(
            strip_unique_suffix("steps_trial_id_position_key"),
            "steps_trial_id_position"
        );
        assert_eq!(
            strip_unique_suffix("projects_name_idx"),
            "projects_name_idx"
        );
    }

    /// `backend/migrations/` に実在する制約名・インデックス名が規約どおり解決できること
    #[test]
    fn test_real_constraint_names_follow_conventions() {
        // 主キー: {table}_pkey
        for (name, entity) in [
            ("projects_pkey", "project"),
            ("trials_pkey", "trial"),
            ("steps_pkey", "step"),
            ("parameters_pkey", "parameter"),
        ] {
            assert!(name.ends_with(PRIMARY_KEY_SUFFIX));
            assert_eq!(
                strip_table_prefix_opt(name, entity),
                Some(PRIMARY_KEY_SUFFIX.trim_start_matches('_'))
            );
        }

        // 一意制約: {table}_{columns}_key
        let field = strip_unique_suffix("steps_trial_id_position_key");
        assert_eq!(strip_table_prefix(field, "step"), "trial_id_position");

        // 一意インデックス: {table}_{columns}_idx
        let field = strip_table_prefix("projects_name_idx", "project");
        assert_eq!(strip_index_suffix(field), "name");

        // 非一意インデックス: {table}_{columns}_idx
        let field = strip_table_prefix("trials_project_id_idx", "trial");
        assert_eq!(strip_index_suffix(field), "project_id");
        let field = strip_table_prefix("parameters_step_id_idx", "parameter");
        assert_eq!(strip_index_suffix(field), "step_id");

        // 外部キー: {table}_{column}_fkey（{table} は参照する側、
        // {column} は {参照先テーブルの単数形}_id）
        for (name, referencing, referenced_column) in [
            ("trials_project_id_fkey", "trial", "project_id"),
            ("steps_trial_id_fkey", "step", "trial_id"),
            ("parameters_step_id_fkey", "parameter", "step_id"),
        ] {
            let body = name.strip_suffix(FOREIGN_KEY_SUFFIX).unwrap();
            assert_eq!(
                strip_table_prefix_opt(body, referencing),
                Some(referenced_column)
            );
            assert!(referenced_column.ends_with(FOREIGN_KEY_COLUMN_SUFFIX));
        }
    }
}
