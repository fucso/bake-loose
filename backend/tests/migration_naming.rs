//! マイグレーション SQL の命名規約検査
//!
//! `backend/migrations/*.sql` を `pg_query`（PostgreSQL 本体のパーサー）で静的に解析し、
//! DB スキーマ命名規約（`.claude/rules/backend/repository.md`「スキーマ命名規約」）に
//! 従っているかを検査する。DB には接続しない。
//!
//! 処理は「解析 → 自前の型へ抽出（`Finding`）→ 純粋関数でルール判定」の3段階。
//!
//! 各ルール（R1〜R7）の内容は `AGENTS.md` 4章「命名規約の静的検査」を参照。

use std::fmt;
use std::fs;
use std::path::Path;

use bake_loose::repository::naming_conventions::{
    FOREIGN_KEY_SUFFIX, INDEX_PREFIX, PRIMARY_KEY_SUFFIX, UNIQUE_CONSTRAINT_SUFFIX,
};
use pg_query::protobuf::{AlterTableType, ConstrType, Constraint, ObjectType};
use pg_query::NodeEnum;

/// PostgreSQL の識別子長の上限（バイト）
const MAX_IDENTIFIER_BYTES: usize = 63;

// ---------------------------------------------------------------------------
// 抽出結果の型
// ---------------------------------------------------------------------------

/// 命名規約の対象となるオブジェクトの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Index,
    PrimaryKey,
    Unique,
    ForeignKey,
}

/// 対象列
#[derive(Debug, Clone, PartialEq, Eq)]
enum Columns {
    Names(Vec<String>),
    /// 式インデックス（列名から期待値を作れない）
    Expression,
    /// 構文から特定できない（`UNIQUE USING INDEX` など）
    Unknown,
}

/// 文の位置（1 始まり）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Loc {
    line: usize,
    col: usize,
}

/// SQL から抽出した「検査すべきもの」
#[derive(Debug, Clone, PartialEq, Eq)]
enum Finding {
    /// 種類・テーブル・対象列・明示された名前（なければ `None`）を持つオブジェクト
    Named {
        kind: Kind,
        table: String,
        columns: Columns,
        name: Option<String>,
        loc: Loc,
    },
    /// `RENAME CONSTRAINT` の変更後の名前
    RenamedConstraint {
        table: String,
        new_name: String,
        loc: Loc,
    },
    /// `ALTER INDEX ... RENAME TO` の変更後の名前
    RenamedIndex { new_name: String, loc: Loc },
    /// 禁止された文・解析できない SQL
    Forbidden { reason: String, loc: Loc },
}

/// 規約違反
#[derive(Debug, Clone, PartialEq, Eq)]
struct Violation {
    file: String,
    loc: Loc,
    reason: String,
    expected: Option<String>,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}  {}",
            self.file, self.loc.line, self.loc.col, self.reason
        )?;
        if let Some(expected) = &self.expected {
            write!(f, "（期待: {expected}）")?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 抽出（SQL → Finding）
// ---------------------------------------------------------------------------

/// 文の先頭（空白・コメントを除いた最初の文字）の位置を行・列にする
fn locate(sql: &str, stmt_location: i32) -> Loc {
    let start = usize::try_from(stmt_location).unwrap_or(0).min(sql.len());
    let mut rest = &sql[start..];
    let mut offset = start;
    loop {
        let trimmed = rest.trim_start();
        offset += rest.len() - trimmed.len();
        rest = trimmed;
        if rest.starts_with("--") {
            let end = rest.find('\n').unwrap_or(rest.len());
            offset += end;
            rest = &rest[end..];
        } else if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |i| i + 2);
            offset += end;
            rest = &rest[end..];
        } else {
            break;
        }
    }
    let before = &sql[..offset];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    Loc { line, col }
}

fn string_nodes(nodes: &[pg_query::protobuf::Node]) -> Vec<String> {
    nodes
        .iter()
        .filter_map(|n| match &n.node {
            Some(NodeEnum::String(s)) => Some(s.sval.clone()),
            _ => None,
        })
        .collect()
}

fn named(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_string())
}

/// 制約 1 つを Finding にする。PK / UNIQUE / FK 以外（CHECK など）は対象外。
/// `column` は列定義に付いた制約のときのその列名
fn constraint_finding(
    table: &str,
    k: &Constraint,
    column: Option<&str>,
    loc: Loc,
) -> Option<Finding> {
    let (kind, key_nodes) = match k.contype() {
        ConstrType::ConstrPrimary => (Kind::PrimaryKey, &k.keys),
        ConstrType::ConstrUnique => (Kind::Unique, &k.keys),
        ConstrType::ConstrForeign => (Kind::ForeignKey, &k.fk_attrs),
        _ => return None,
    };
    let columns = match (column, string_nodes(key_nodes)) {
        _ if !k.indexname.is_empty() => Columns::Unknown,
        (Some(col), names) if names.is_empty() => Columns::Names(vec![col.to_string()]),
        (_, names) if !names.is_empty() => Columns::Names(names),
        _ => Columns::Unknown,
    };
    Some(Finding::Named {
        kind,
        table: table.to_string(),
        columns,
        name: named(&k.conname),
        loc,
    })
}

fn column_def_findings(
    table: &str,
    cd: &pg_query::protobuf::ColumnDef,
    loc: Loc,
    out: &mut Vec<Finding>,
) {
    for c in &cd.constraints {
        if let Some(NodeEnum::Constraint(k)) = &c.node {
            out.extend(constraint_finding(table, k, Some(&cd.colname), loc));
        }
    }
}

fn statement_findings(node: &NodeEnum, loc: Loc, out: &mut Vec<Finding>) {
    match node {
        NodeEnum::CreateStmt(c) => {
            let table = c.relation.as_ref().map_or("", |r| r.relname.as_str());
            for elt in &c.table_elts {
                match &elt.node {
                    Some(NodeEnum::ColumnDef(cd)) => column_def_findings(table, cd, loc, out),
                    Some(NodeEnum::Constraint(k)) => {
                        out.extend(constraint_finding(table, k, None, loc));
                    }
                    _ => {}
                }
            }
        }
        NodeEnum::AlterTableStmt(a) => {
            let table = a.relation.as_ref().map_or("", |r| r.relname.as_str());
            for cmd in &a.cmds {
                let Some(NodeEnum::AlterTableCmd(cmd)) = &cmd.node else {
                    continue;
                };
                let def = cmd.def.as_ref().and_then(|d| d.node.as_ref());
                match (cmd.subtype(), def) {
                    (AlterTableType::AtAddConstraint, Some(NodeEnum::Constraint(k))) => {
                        out.extend(constraint_finding(table, k, None, loc));
                    }
                    (AlterTableType::AtAddColumn, Some(NodeEnum::ColumnDef(cd))) => {
                        column_def_findings(table, cd, loc, out);
                    }
                    _ => {}
                }
            }
        }
        NodeEnum::IndexStmt(i) => {
            let columns = i
                .index_params
                .iter()
                .map(|p| match &p.node {
                    Some(NodeEnum::IndexElem(e)) if !e.name.is_empty() => Some(e.name.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .map_or(Columns::Expression, Columns::Names);
            out.push(Finding::Named {
                kind: Kind::Index,
                table: i
                    .relation
                    .as_ref()
                    .map_or("", |r| r.relname.as_str())
                    .to_string(),
                columns,
                name: named(&i.idxname),
                loc,
            });
        }
        NodeEnum::RenameStmt(r) => match r.rename_type() {
            ObjectType::ObjectTabconstraint => out.push(Finding::RenamedConstraint {
                table: r
                    .relation
                    .as_ref()
                    .map_or("", |x| x.relname.as_str())
                    .to_string(),
                new_name: r.newname.clone(),
                loc,
            }),
            ObjectType::ObjectIndex => out.push(Finding::RenamedIndex {
                new_name: r.newname.clone(),
                loc,
            }),
            ObjectType::ObjectTable => out.push(Finding::Forbidden {
                reason: "テーブル名の変更は禁止（制約名に古いテーブル名が残るため）".into(),
                loc,
            }),
            ObjectType::ObjectColumn => out.push(Finding::Forbidden {
                reason: "カラム名の変更は禁止（制約名に古いカラム名が残るため）".into(),
                loc,
            }),
            _ => {}
        },
        NodeEnum::DoStmt(_) => out.push(Finding::Forbidden {
            reason: "DO ブロックは静的に判定できないため禁止".into(),
            loc,
        }),
        _ => {}
    }
}

/// SQL 全体から Finding を抽出する。解析エラーは `Forbidden` にする。
fn extract(sql: &str) -> Vec<Finding> {
    let parsed = match pg_query::parse(sql, pg_query::ParserOptions::default()) {
        Ok(p) => p,
        Err(e) => {
            return vec![Finding::Forbidden {
                reason: format!("SQL を解析できない: {e}"),
                loc: Loc { line: 1, col: 1 },
            }]
        }
    };
    let mut out = Vec::new();
    for raw in &parsed.protobuf.stmts {
        if let Some(node) = raw.stmt.as_ref().and_then(|s| s.node.as_ref()) {
            statement_findings(node, locate(sql, raw.stmt_location), &mut out);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 判定（Finding → Violation、純粋関数）
// ---------------------------------------------------------------------------

/// 期待される名前
enum Expected {
    Exact(String),
    Prefix(String),
}

impl Expected {
    fn matches(&self, actual: &str) -> bool {
        match self {
            Expected::Exact(n) => actual == n,
            Expected::Prefix(p) => actual.starts_with(p),
        }
    }

    fn display(&self) -> String {
        match self {
            Expected::Exact(n) => n.clone(),
            Expected::Prefix(p) => format!("{p}...（前方一致）"),
        }
    }
}

/// 規約上の名前を組み立てる。`Columns::Unknown` のときは組み立てられない。
fn expected_name(kind: Kind, table: &str, columns: &Columns) -> Option<Expected> {
    let joined = match columns {
        Columns::Names(cols) => Some(cols.join("_")),
        _ => None,
    };
    match (kind, joined) {
        (Kind::PrimaryKey, _) => Some(Expected::Exact(format!("{table}{PRIMARY_KEY_SUFFIX}"))),
        (Kind::Index, Some(cols)) => Some(Expected::Exact(format!("{INDEX_PREFIX}{table}_{cols}"))),
        (Kind::Index, None) if *columns == Columns::Expression => {
            Some(Expected::Prefix(format!("{INDEX_PREFIX}{table}_")))
        }
        (Kind::Unique, Some(cols)) => Some(Expected::Exact(format!(
            "{table}_{cols}{UNIQUE_CONSTRAINT_SUFFIX}"
        ))),
        (Kind::ForeignKey, Some(cols)) => Some(Expected::Exact(format!(
            "{table}_{cols}{FOREIGN_KEY_SUFFIX}"
        ))),
        _ => None,
    }
}

fn check(file: &str, finding: &Finding) -> Option<Violation> {
    let violation = |loc: Loc, reason: String, expected: Option<String>| {
        Some(Violation {
            file: file.to_string(),
            loc,
            reason,
            expected,
        })
    };
    match finding {
        Finding::Forbidden { reason, loc } => violation(*loc, reason.clone(), None),
        Finding::RenamedIndex { new_name, loc } => {
            if !new_name.starts_with(INDEX_PREFIX) {
                violation(
                    *loc,
                    format!("変更後のインデックス名 `{new_name}` が規約外"),
                    Some(format!("{INDEX_PREFIX}...")),
                )
            } else {
                None
            }
        }
        Finding::RenamedConstraint {
            table,
            new_name,
            loc,
        } => {
            let suffixes = [
                PRIMARY_KEY_SUFFIX,
                UNIQUE_CONSTRAINT_SUFFIX,
                FOREIGN_KEY_SUFFIX,
            ];
            let table_prefix = format!("{table}_");
            if !new_name.starts_with(&table_prefix)
                || !suffixes.iter().any(|s| new_name.ends_with(s))
            {
                violation(
                    *loc,
                    format!("変更後の制約名 `{new_name}` が規約外"),
                    Some(format!("{table_prefix}...{}", suffixes.join(" / "))),
                )
            } else {
                None
            }
        }
        Finding::Named {
            kind,
            table,
            columns,
            name,
            loc,
        } => {
            let expected = expected_name(*kind, table, columns);
            let Some(expected) = expected else {
                // PK 以外で対象列を特定できない場合は判定できないため違反
                return violation(
                    *loc,
                    format!("{table} の {kind:?} の対象列を構文から特定できない"),
                    None,
                );
            };
            if let Expected::Exact(e) = &expected {
                if e.len() > MAX_IDENTIFIER_BYTES {
                    return violation(
                        *loc,
                        "期待される名前が 63 バイトを超える（PostgreSQL が切り詰める）".to_string(),
                        Some(e.clone()),
                    );
                }
            }
            match name {
                None if *kind == Kind::Index => violation(
                    *loc,
                    "インデックス名は必須".into(),
                    Some(expected.display()),
                ),
                None => None,
                Some(n) if expected.matches(n) => None,
                Some(n) => violation(
                    *loc,
                    format!("名前 `{n}` が規約外"),
                    Some(expected.display()),
                ),
            }
        }
    }
}

/// SQL 文字列を検査して違反を返す
fn check_sql(file: &str, sql: &str) -> Vec<Violation> {
    extract(sql).iter().filter_map(|f| check(file, f)).collect()
}

/// `backend/migrations/*.sql` をファイル名順に検査する
fn check_migrations_dir(dir: &Path) -> Vec<Violation> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .expect("migrations ディレクトリを読めない")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "sql"))
        .collect();
    files.sort();
    files
        .iter()
        .flat_map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let sql = fs::read_to_string(path).expect("マイグレーションを読めない");
            check_sql(&name, &sql)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn violations(sql: &str) -> Vec<Violation> {
        check_sql("test.sql", sql)
    }

    /// 違反が 1 件で、期待される名前（または理由の一部）を含むことを確認する
    fn assert_single(sql: &str, expected: Option<&str>, reason_part: &str) {
        let vs = violations(sql);
        assert_eq!(vs.len(), 1, "違反は 1 件のはず: {vs:?}");
        assert_eq!(vs[0].expected.as_deref(), expected, "{}", vs[0]);
        assert!(vs[0].reason.contains(reason_part), "{}", vs[0]);
    }

    #[test]
    fn test_migrations_have_no_violations() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let vs = check_migrations_dir(&dir);
        let list = vs
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(vs.is_empty(), "命名規約違反が {} 件:\n{list}", vs.len());
    }

    #[test]
    fn test_r1_unnamed_index() {
        assert_single(
            "CREATE INDEX ON trials(project_id);",
            Some("idx_trials_project_id"),
            "必須",
        );
    }

    #[test]
    fn test_r1_index_name_out_of_convention() {
        assert_single(
            "CREATE UNIQUE INDEX uq_projects_name ON projects(name);",
            Some("idx_projects_name"),
            "規約外",
        );
    }

    #[test]
    fn test_r1_expression_index_requires_prefix_only() {
        assert!(
            violations("CREATE INDEX idx_projects_lower_name ON projects(lower(name));").is_empty()
        );
        assert_single(
            "CREATE INDEX lower_name ON projects(lower(name));",
            Some("idx_projects_...（前方一致）"),
            "規約外",
        );
    }

    #[test]
    fn test_r2_primary_key_name_out_of_convention() {
        assert_single(
            "CREATE TABLE tags (id UUID CONSTRAINT pk_tags PRIMARY KEY);",
            Some("tags_pkey"),
            "規約外",
        );
    }

    #[test]
    fn test_r3_unique_name_out_of_convention() {
        assert_single(
            "ALTER TABLE steps ADD CONSTRAINT uq_steps UNIQUE (trial_id, position);",
            Some("steps_trial_id_position_key"),
            "規約外",
        );
    }

    #[test]
    fn test_r3_foreign_key_name_uses_referencing_columns() {
        assert_single(
            "ALTER TABLE trials ADD CONSTRAINT fk FOREIGN KEY (project_id) REFERENCES projects(id);",
            Some("trials_project_id_fkey"),
            "規約外",
        );
    }

    #[test]
    fn test_r3_column_constraint_uses_column_name() {
        assert_single(
            "CREATE TABLE notes (step_id UUID CONSTRAINT bad REFERENCES steps(id));",
            Some("notes_step_id_fkey"),
            "規約外",
        );
    }

    #[test]
    fn test_r3_unique_using_index_is_violation() {
        let vs =
            violations("ALTER TABLE steps ADD CONSTRAINT steps_x_key UNIQUE USING INDEX idx_x;");
        assert_eq!(vs.len(), 1, "{vs:?}");
        assert!(vs[0].reason.contains("特定できない"), "{}", vs[0]);
    }

    #[test]
    fn test_r4_index_name_over_63_bytes() {
        let col = "a".repeat(60);
        let sql = format!("CREATE INDEX idx_projects_{col} ON projects({col});");
        // パーサーが明示名を 63 バイトに切り詰めるため、期待される名前の長さで検出する
        assert_single(&sql, Some(&format!("idx_projects_{col}")), "63 バイト");
    }

    #[test]
    fn test_r4_constraint_name_over_63_bytes() {
        let col = "c".repeat(60);
        let sql = format!("ALTER TABLE steps ADD UNIQUE ({col});");
        assert_single(&sql, Some(&format!("steps_{col}_key")), "63 バイト");
    }

    #[test]
    fn test_r5_unparsable_sql() {
        assert_single("CREATE TABLE (;", None, "解析できない");
    }

    #[test]
    fn test_r5_do_block() {
        assert_single("DO $$ BEGIN NULL; END $$;", None, "DO ブロック");
    }

    #[test]
    fn test_r6_renamed_constraint() {
        assert_single(
            "ALTER TABLE steps RENAME CONSTRAINT steps_trial_id_position_key TO uq_steps;",
            Some("steps_..._pkey / _key / _fkey"),
            "規約外",
        );
        assert!(violations(
            "ALTER TABLE steps RENAME CONSTRAINT old_key TO steps_trial_id_position_key;"
        )
        .is_empty());
    }

    #[test]
    fn test_r6_renamed_index() {
        assert_single(
            "ALTER INDEX idx_projects_name RENAME TO projects_name_idx;",
            Some("idx_..."),
            "規約外",
        );
        assert!(violations("ALTER INDEX old RENAME TO idx_projects_name;").is_empty());
    }

    #[test]
    fn test_r7_table_rename_is_forbidden() {
        assert_single(
            "ALTER TABLE steps RENAME TO stages;",
            None,
            "テーブル名の変更",
        );
    }

    #[test]
    fn test_r7_column_rename_is_forbidden() {
        assert_single(
            "ALTER TABLE steps RENAME COLUMN position TO sort_order;",
            None,
            "カラム名の変更",
        );
    }

    #[test]
    fn test_conforming_sql_has_no_violations() {
        let sql = "
            CREATE TABLE trials (
                id UUID PRIMARY KEY,
                project_id UUID NOT NULL REFERENCES projects(id),
                status VARCHAR(20) NOT NULL CHECK (status <> ''),
                CONSTRAINT trials_pkey2_check CHECK (id IS NOT NULL)
            );
            CREATE TABLE steps (
                id UUID CONSTRAINT steps_pkey PRIMARY KEY,
                trial_id UUID NOT NULL CONSTRAINT steps_trial_id_fkey REFERENCES trials(id),
                position SMALLINT NOT NULL,
                UNIQUE (trial_id, position)
            );
            CREATE UNIQUE INDEX idx_steps_trial_id_position ON steps(trial_id, position);
            ALTER TABLE steps DROP CONSTRAINT steps_trial_id_position_key;
            ALTER TABLE steps
                ADD CONSTRAINT steps_trial_id_position_key
                UNIQUE (trial_id, position) DEFERRABLE INITIALLY IMMEDIATE;
            ALTER TABLE parameters
                ADD CONSTRAINT parameters_step_id_trial_id_fkey
                FOREIGN KEY (step_id, trial_id) REFERENCES steps(id, trial_id) ON DELETE RESTRICT;
            ALTER TABLE trials ADD COLUMN completed_at TIMESTAMP WITH TIME ZONE;
        ";
        let vs = violations(sql);
        assert!(vs.is_empty(), "{vs:?}");
    }

    #[test]
    fn test_violation_report_format() {
        let sql = "-- コメント\n\nCREATE INDEX ON trials(project_id);\n";
        let vs = check_sql("20260101000000_x.sql", sql);
        assert_eq!(vs.len(), 1);
        assert_eq!(
            vs[0].to_string(),
            "20260101000000_x.sql:3:1  インデックス名は必須（期待: idx_trials_project_id）"
        );
    }
}
