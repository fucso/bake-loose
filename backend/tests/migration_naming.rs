//! マイグレーション SQL の命名規約検査
//!
//! `backend/migrations/*.sql` を `pg_query`（PostgreSQL 本体のパーサー）で静的に解析し、
//! DB スキーマ命名規約（`.claude/rules/backend/repository.md`「スキーマ命名規約」）、
//! すなわち「スキーマオブジェクトの名前を一切明示しない」に従っているかを検査する。
//! DB には接続しない。
//!
//! 各ルール（R1〜R3）の内容は `AGENTS.md` 4章「命名規約の静的検査」を参照。

use std::fmt;
use std::fs;
use std::path::Path;

use pg_query::protobuf::{AlterTableType, ConstrType, Constraint, ObjectType};
use pg_query::NodeEnum;

/// 文の位置（1 始まり）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Loc {
    line: usize,
    col: usize,
}

/// 違反したルール
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// R1: 名前の指定禁止
    ExplicitName,
    /// R2: 解析できない SQL・DO ブロック
    Unanalyzable,
    /// R3: リネーム禁止
    Rename,
}

impl Rule {
    fn id(self) -> &'static str {
        match self {
            Rule::ExplicitName => "R1",
            Rule::Unanalyzable => "R2",
            Rule::Rename => "R3",
        }
    }
}

/// 規約違反
#[derive(Debug, Clone, PartialEq, Eq)]
struct Violation {
    file: String,
    loc: Loc,
    rule: Rule,
    reason: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}  [{}] {}",
            self.file,
            self.loc.line,
            self.loc.col,
            self.rule.id(),
            self.reason
        )
    }
}

// ---------------------------------------------------------------------------
// 抽出（SQL → 違反の候補）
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

/// ルール・理由・位置の組（ファイル名を付ける前の違反）
type Hit = (Rule, String, Loc);

/// 制約 1 つを検査する。種類（PK / UNIQUE / FK / CHECK など）を問わず名前の指定を禁止する
fn check_constraint(k: &Constraint, loc: Loc, out: &mut Vec<Hit>) {
    if !k.conname.is_empty() {
        out.push((
            Rule::ExplicitName,
            format!("CONSTRAINT {} で名前を指定している", k.conname),
            loc,
        ));
    } else if !k.indexname.is_empty()
        && matches!(
            k.contype(),
            ConstrType::ConstrUnique | ConstrType::ConstrPrimary
        )
    {
        out.push((
            Rule::ExplicitName,
            format!(
                "USING INDEX {} で制約名を指定している（制約がインデックス名を引き継ぐ）",
                k.indexname
            ),
            loc,
        ));
    }
}

fn check_column_def(cd: &pg_query::protobuf::ColumnDef, loc: Loc, out: &mut Vec<Hit>) {
    for c in &cd.constraints {
        if let Some(NodeEnum::Constraint(k)) = &c.node {
            check_constraint(k, loc, out);
        }
    }
}

fn statement_hits(node: &NodeEnum, loc: Loc, out: &mut Vec<Hit>) {
    match node {
        NodeEnum::CreateStmt(c) => {
            for elt in &c.table_elts {
                match &elt.node {
                    Some(NodeEnum::ColumnDef(cd)) => check_column_def(cd, loc, out),
                    Some(NodeEnum::Constraint(k)) => check_constraint(k, loc, out),
                    _ => {}
                }
            }
        }
        NodeEnum::AlterTableStmt(a) => {
            for cmd in &a.cmds {
                let Some(NodeEnum::AlterTableCmd(cmd)) = &cmd.node else {
                    continue;
                };
                let def = cmd.def.as_ref().and_then(|d| d.node.as_ref());
                match (cmd.subtype(), def) {
                    (AlterTableType::AtAddConstraint, Some(NodeEnum::Constraint(k))) => {
                        check_constraint(k, loc, out);
                    }
                    (AlterTableType::AtAddColumn, Some(NodeEnum::ColumnDef(cd))) => {
                        check_column_def(cd, loc, out);
                    }
                    _ => {}
                }
            }
        }
        NodeEnum::IndexStmt(i) if !i.idxname.is_empty() => out.push((
            Rule::ExplicitName,
            format!("CREATE INDEX {} で名前を指定している", i.idxname),
            loc,
        )),
        NodeEnum::RenameStmt(r) => {
            let target = match r.rename_type() {
                ObjectType::ObjectTable => "テーブル名",
                ObjectType::ObjectColumn => "カラム名",
                ObjectType::ObjectTabconstraint => "制約名",
                ObjectType::ObjectIndex => "インデックス名",
                _ => return,
            };
            out.push((Rule::Rename, format!("{target}の変更は禁止"), loc));
        }
        NodeEnum::DoStmt(_) => out.push((
            Rule::Unanalyzable,
            "DO ブロックは静的に判定できないため禁止".into(),
            loc,
        )),
        _ => {}
    }
}

/// SQL 全体から違反の候補を抽出する。解析エラーも違反にする。
fn extract(sql: &str) -> Vec<Hit> {
    let parsed = match pg_query::parse(sql, pg_query::ParserOptions::default()) {
        Ok(p) => p,
        Err(e) => {
            return vec![(
                Rule::Unanalyzable,
                format!("SQL を解析できない: {e}"),
                Loc { line: 1, col: 1 },
            )]
        }
    };
    let mut out = Vec::new();
    for raw in &parsed.protobuf.stmts {
        if let Some(node) = raw.stmt.as_ref().and_then(|s| s.node.as_ref()) {
            statement_hits(node, locate(sql, raw.stmt_location), &mut out);
        }
    }
    out
}

/// SQL 文字列を検査して違反を返す
fn check_sql(file: &str, sql: &str) -> Vec<Violation> {
    extract(sql)
        .into_iter()
        .map(|(rule, reason, loc)| Violation {
            file: file.to_string(),
            loc,
            rule,
            reason,
        })
        .collect()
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

    fn rules(sql: &str) -> Vec<Rule> {
        check_sql("test.sql", sql)
            .into_iter()
            .map(|v| v.rule)
            .collect()
    }

    /// 違反する SQL と、名前を除いた準拠 SQL を対にして検査する
    fn assert_pair(violating: &str, expected: Rule, conforming: &str) {
        assert_eq!(rules(violating), vec![expected], "違反: {violating}");
        assert_eq!(rules(conforming), vec![], "準拠: {conforming}");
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
    fn test_r1_explicit_index_name() {
        assert_pair(
            "CREATE UNIQUE INDEX idx_projects_name ON projects(name);",
            Rule::ExplicitName,
            "CREATE UNIQUE INDEX ON projects(name);",
        );
        assert_pair(
            "CREATE INDEX idx_trials_project_id ON trials(project_id);",
            Rule::ExplicitName,
            "CREATE INDEX ON trials(project_id);",
        );
    }

    /// デフォルト名と同じ名前でも、明示していれば違反
    #[test]
    fn test_r1_explicit_name_equal_to_default_is_violation() {
        assert_pair(
            "CREATE INDEX trials_project_id_idx ON trials(project_id);",
            Rule::ExplicitName,
            "CREATE INDEX ON trials(project_id);",
        );
    }

    #[test]
    fn test_r1_explicit_constraint_name_in_create_table() {
        assert_pair(
            "CREATE TABLE tags (id UUID CONSTRAINT tags_pkey PRIMARY KEY);",
            Rule::ExplicitName,
            "CREATE TABLE tags (id UUID PRIMARY KEY);",
        );
        assert_pair(
            "CREATE TABLE tags (id UUID, CONSTRAINT tags_id_key UNIQUE (id));",
            Rule::ExplicitName,
            "CREATE TABLE tags (id UUID, UNIQUE (id));",
        );
        assert_pair(
            "CREATE TABLE notes (step_id UUID CONSTRAINT bad REFERENCES steps(id));",
            Rule::ExplicitName,
            "CREATE TABLE notes (step_id UUID REFERENCES steps(id));",
        );
    }

    #[test]
    fn test_r1_explicit_check_constraint_name() {
        assert_pair(
            "CREATE TABLE tags (n INT CONSTRAINT positive CHECK (n > 0));",
            Rule::ExplicitName,
            "CREATE TABLE tags (n INT CHECK (n > 0));",
        );
    }

    #[test]
    fn test_r1_add_constraint_with_name() {
        assert_pair(
            "ALTER TABLE steps ADD CONSTRAINT uq_steps UNIQUE (trial_id, position);",
            Rule::ExplicitName,
            "ALTER TABLE steps ADD UNIQUE (trial_id, position);",
        );
        assert_pair(
            "ALTER TABLE trials ADD CONSTRAINT fk FOREIGN KEY (project_id) REFERENCES projects(id);",
            Rule::ExplicitName,
            "ALTER TABLE trials ADD FOREIGN KEY (project_id) REFERENCES projects(id);",
        );
    }

    #[test]
    fn test_r1_add_column_with_named_constraint() {
        assert_pair(
            "ALTER TABLE trials ADD COLUMN note TEXT CONSTRAINT note_not_empty CHECK (note <> '');",
            Rule::ExplicitName,
            "ALTER TABLE trials ADD COLUMN note TEXT CHECK (note <> '');",
        );
    }

    #[test]
    fn test_r1_using_index_is_violation() {
        assert_pair(
            "ALTER TABLE steps ADD UNIQUE USING INDEX steps_x_idx;",
            Rule::ExplicitName,
            "ALTER TABLE steps ADD UNIQUE (trial_id, position);",
        );
        assert_pair(
            "ALTER TABLE steps ADD PRIMARY KEY USING INDEX steps_x_idx;",
            Rule::ExplicitName,
            "ALTER TABLE steps ADD PRIMARY KEY (id);",
        );
    }

    #[test]
    fn test_r2_unparsable_sql() {
        assert_pair(
            "CREATE TABLE (;",
            Rule::Unanalyzable,
            "CREATE TABLE tags (id UUID);",
        );
    }

    #[test]
    fn test_r2_do_block() {
        assert_pair("DO $$ BEGIN NULL; END $$;", Rule::Unanalyzable, "SELECT 1;");
    }

    #[test]
    fn test_r3_rename_is_forbidden() {
        for sql in [
            "ALTER TABLE steps RENAME TO stages;",
            "ALTER TABLE steps RENAME COLUMN position TO sort_order;",
            "ALTER TABLE steps RENAME CONSTRAINT steps_trial_id_position_key TO uq_steps;",
            "ALTER INDEX projects_name_idx RENAME TO uq_projects;",
        ] {
            assert_eq!(rules(sql), vec![Rule::Rename], "{sql}");
        }
        // 名前を変えない変更は対象外
        assert_eq!(
            rules("ALTER TABLE steps ALTER COLUMN position SET NOT NULL;"),
            vec![]
        );
    }

    #[test]
    fn test_conforming_sql_has_no_violations() {
        let sql = "
            CREATE TABLE trials (
                id UUID PRIMARY KEY,
                project_id UUID NOT NULL REFERENCES projects(id),
                status VARCHAR(20) NOT NULL CHECK (status <> ''),
                CHECK (id IS NOT NULL)
            );
            CREATE TABLE steps (
                id UUID PRIMARY KEY,
                trial_id UUID NOT NULL REFERENCES trials(id),
                position SMALLINT NOT NULL,
                UNIQUE (trial_id, position)
            );
            CREATE UNIQUE INDEX ON steps(trial_id, position);
            CREATE INDEX ON projects(lower(name));
            ALTER TABLE steps DROP CONSTRAINT steps_trial_id_position_key;
            ALTER TABLE steps
                ADD UNIQUE (trial_id, position) DEFERRABLE INITIALLY IMMEDIATE;
            ALTER TABLE parameters
                ADD FOREIGN KEY (step_id, trial_id) REFERENCES steps(id, trial_id) ON DELETE RESTRICT;
            ALTER TABLE trials ADD COLUMN completed_at TIMESTAMP WITH TIME ZONE;
        ";
        assert_eq!(rules(sql), vec![]);
    }

    #[test]
    fn test_violation_report_format() {
        let sql = "-- コメント\n\nCREATE INDEX idx_trials_project_id ON trials(project_id);\n";
        let vs = check_sql("20260101000000_x.sql", sql);
        assert_eq!(vs.len(), 1);
        assert_eq!(
            vs[0].to_string(),
            "20260101000000_x.sql:3:1  [R1] CREATE INDEX idx_trials_project_id で名前を指定している"
        );
    }
}
