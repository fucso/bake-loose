//! マイグレーション SQL の命名規約検査
//!
//! `backend/migrations/*.sql` を `pg_query`（PostgreSQL 本体のパーサー）で静的に解析し、
//! DB スキーマ命名規約「スキーマオブジェクトの名前を一切明示せず PostgreSQL のデフォルト名を使う」に
//! 従っているかを検査する。
//! マイグレーションの検査自体は DB に接続しない（テストケースの準拠 SQL がデフォルト名を生むかの確認だけ、
//! `#[sqlx::test]` の使い捨て DB を使う）。
//!
//! 各ルール（R1〜R4）の内容は、このファイルの各検査のコメントと違反メッセージを参照。

use std::fmt;
use std::fs;
use std::path::Path;

use pg_query::protobuf::{
    AlterTableType, ColumnDef, ConstrType, Constraint, CreateStmt, ObjectType, Token,
};
use pg_query::NodeEnum;

/// 違反の位置（1 始まり）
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
    /// R2: 名前を引き継ぐ構文の禁止
    InheritedName,
    /// R3: 静的に判定できない SQL の禁止
    ///
    /// 関数・プロシージャを使わない方針ではない。本体を静的に検査する手段が無く、必要なものも
    /// 現状無いため禁止している。必要になったら、定義は許可して `CALL` や呼び出しだけを禁止する
    /// などの形に緩めてよい（`parse_plpgsql` はトリガー関数の解析に失敗するため、本体の解析には頼れない）。
    Unanalyzable,
    /// R4: リネーム禁止
    Rename,
}

impl Rule {
    fn id(self) -> &'static str {
        match self {
            Rule::ExplicitName => "R1",
            Rule::InheritedName => "R2",
            Rule::Unanalyzable => "R3",
            Rule::Rename => "R4",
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

/// バイト位置から、空白・コメントを読み飛ばした最初の文字の行・列を求める
fn locate(sql: &str, location: i32) -> Loc {
    let start = usize::try_from(location).unwrap_or(0).min(sql.len());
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

/// 1 文を検査するときの文脈
struct Stmt<'a> {
    sql: &'a str,
    /// 文の先頭のバイト位置
    location: i32,
}

impl Stmt<'_> {
    /// ノードの位置。位置情報を持たないノード（-1）は文の先頭にする
    fn at(&self, location: i32) -> Loc {
        locate(
            self.sql,
            if location >= 0 {
                location
            } else {
                self.location
            },
        )
    }

    fn start(&self) -> Loc {
        self.at(-1)
    }
}

/// 制約 1 つを検査する。種類（PK / UNIQUE / FK / CHECK など）を問わない
fn check_constraint(stmt: &Stmt, k: &Constraint, out: &mut Vec<Hit>) {
    let loc = stmt.at(k.location);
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
            Rule::InheritedName,
            format!(
                "USING INDEX {} で制約がインデックス名を引き継ぐ",
                k.indexname
            ),
            loc,
        ));
    }
}

fn check_column_def(stmt: &Stmt, cd: &ColumnDef, out: &mut Vec<Hit>) {
    for c in &cd.constraints {
        if let Some(NodeEnum::Constraint(k)) = &c.node {
            check_constraint(stmt, k, out);
        }
    }
}

/// `CREATE TABLE`（`CREATE FOREIGN TABLE` の本体を含む）を検査する
fn check_create_table(stmt: &Stmt, c: &CreateStmt, out: &mut Vec<Hit>) {
    if c.partbound.is_some() {
        out.push((
            Rule::InheritedName,
            "PARTITION OF はパーティションが親テーブルの制約名を引き継ぐ".into(),
            stmt.start(),
        ));
    } else if !c.inh_relations.is_empty() {
        out.push((
            Rule::InheritedName,
            "INHERITS は子テーブルが親テーブルの CHECK 制約名を引き継ぐ".into(),
            stmt.start(),
        ));
    }
    for elt in &c.table_elts {
        match &elt.node {
            Some(NodeEnum::ColumnDef(cd)) => check_column_def(stmt, cd, out),
            Some(NodeEnum::Constraint(k)) => check_constraint(stmt, k, out),
            Some(NodeEnum::TableLikeClause(_)) => out.push((
                Rule::InheritedName,
                "LIKE はコピー元テーブルの CHECK 制約名を引き継ぐ".into(),
                stmt.start(),
            )),
            _ => {}
        }
    }
}

fn statement_hits(stmt: &Stmt, node: &NodeEnum, out: &mut Vec<Hit>) {
    match node {
        NodeEnum::CreateStmt(c) => check_create_table(stmt, c, out),
        NodeEnum::CreateForeignTableStmt(f) => {
            if let Some(c) = &f.base_stmt {
                check_create_table(stmt, c, out);
            }
        }
        NodeEnum::CreateSchemaStmt(s) => {
            for elt in &s.schema_elts {
                if let Some(node) = &elt.node {
                    statement_hits(stmt, node, out);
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
                        check_constraint(stmt, k, out);
                    }
                    (AlterTableType::AtAddColumn, Some(NodeEnum::ColumnDef(cd))) => {
                        check_column_def(stmt, cd, out);
                    }
                    (AlterTableType::AtAddInherit, _) => out.push((
                        Rule::InheritedName,
                        "INHERIT は親テーブルの CHECK 制約名に依存する".into(),
                        stmt.start(),
                    )),
                    (AlterTableType::AtAttachPartition, _) => out.push((
                        Rule::InheritedName,
                        "ATTACH PARTITION はパーティションが親テーブルの制約名を引き継ぐ".into(),
                        stmt.start(),
                    )),
                    _ => {}
                }
            }
        }
        NodeEnum::CreateDomainStmt(d) => {
            for c in &d.constraints {
                if let Some(NodeEnum::Constraint(k)) = &c.node {
                    check_constraint(stmt, k, out);
                }
            }
        }
        NodeEnum::AlterDomainStmt(d) => {
            if let Some(NodeEnum::Constraint(k)) = d.def.as_ref().and_then(|n| n.node.as_ref()) {
                check_constraint(stmt, k, out);
            }
        }
        NodeEnum::IndexStmt(i) if !i.idxname.is_empty() => out.push((
            Rule::ExplicitName,
            format!("CREATE INDEX {} で名前を指定している", i.idxname),
            stmt.start(),
        )),
        NodeEnum::RenameStmt(r) => {
            let target = match r.rename_type() {
                ObjectType::ObjectTable => "テーブル名",
                ObjectType::ObjectColumn => "カラム名",
                ObjectType::ObjectTabconstraint => "制約名",
                ObjectType::ObjectDomconstraint => "ドメインの制約名",
                ObjectType::ObjectIndex => "インデックス名",
                _ => return,
            };
            out.push((Rule::Rename, format!("{target}の変更は禁止"), stmt.start()));
        }
        NodeEnum::DoStmt(_) => out.push((
            Rule::Unanalyzable,
            "DO ブロックは本体が文字列のため静的に判定できない".into(),
            stmt.start(),
        )),
        NodeEnum::CreateFunctionStmt(f) => out.push((
            Rule::Unanalyzable,
            format!(
                "{} は本体が文字列のため静的に判定できない（現状不要なため禁止）",
                if f.is_procedure {
                    "CREATE PROCEDURE"
                } else {
                    "CREATE FUNCTION"
                }
            ),
            stmt.start(),
        )),
        _ => {}
    }
}

/// 解析エラーになった文の先頭の位置を探す
///
/// pg_query のエラーは位置を持たないため、字句解析で `;` ごとに文を区切って 1 文ずつ解析し、
/// 最初に失敗した文の先頭を返す。字句解析自体に失敗した場合はファイルの先頭にする。
fn locate_parse_error(sql: &str) -> Loc {
    let Ok(scanned) = pg_query::scan(sql) else {
        return Loc { line: 1, col: 1 };
    };
    let mut start = 0;
    let ends = scanned
        .tokens
        .iter()
        .filter(|t| t.token == Token::Ascii59 as i32)
        .map(|t| t.end as usize)
        .chain(std::iter::once(sql.len()));
    for end in ends {
        if pg_query::parse(&sql[start..end], pg_query::ParserOptions::default()).is_err() {
            return locate(sql, start as i32);
        }
        start = end;
    }
    Loc { line: 1, col: 1 }
}

/// SQL 全体から違反の候補を抽出する。解析エラーも違反にする。
fn extract(sql: &str) -> Vec<Hit> {
    let parsed = match pg_query::parse(sql, pg_query::ParserOptions::default()) {
        Ok(p) => p,
        Err(e) => {
            return vec![(
                Rule::Unanalyzable,
                format!("SQL を解析できない: {e}"),
                locate_parse_error(sql),
            )]
        }
    };
    let mut out = Vec::new();
    for raw in &parsed.protobuf.stmts {
        if let Some(node) = raw.stmt.as_ref().and_then(|s| s.node.as_ref()) {
            let stmt = Stmt {
                sql,
                location: raw.stmt_location,
            };
            statement_hits(&stmt, node, &mut out);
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
    use sqlx::PgPool;

    /// ルールごとのテストケース
    struct CaseSet {
        /// 対象のルール
        rule: Rule,
        /// 違反が出ない SQL（実 DB に適用できること）
        conforming: &'static str,
        /// `conforming` を適用すると PostgreSQL が付けるデフォルト名
        expect: &'static [&'static str],
        /// `rule` の違反になる SQL と、それが違反である理由
        cases: &'static [(&'static str, &'static str)],
    }

    const CASE_SETS: &[CaseSet] = &[
        CaseSet {
            rule: Rule::ExplicitName,
            conforming: "
                CREATE TABLE tags (
                    id UUID PRIMARY KEY,
                    project_id UUID NOT NULL REFERENCES projects(id),
                    a INT NOT NULL CHECK (a > 0),
                    b INT NOT NULL,
                    label TEXT NOT NULL,
                    UNIQUE (a, b)
                );
                CREATE INDEX ON tags(project_id);
                CREATE UNIQUE INDEX ON tags(label);
                CREATE INDEX ON tags(lower(label));
                CREATE TABLE tag_links (
                    id UUID PRIMARY KEY,
                    a INT NOT NULL,
                    b INT NOT NULL,
                    position INT NOT NULL,
                    UNIQUE (id, position)
                );
                ALTER TABLE tag_links ADD FOREIGN KEY (a, b) REFERENCES tags(a, b) ON DELETE RESTRICT;
                ALTER TABLE tag_links DROP CONSTRAINT tag_links_id_position_key;
                ALTER TABLE tag_links ADD UNIQUE (id, position) DEFERRABLE INITIALLY IMMEDIATE;
                ALTER TABLE tag_links ADD COLUMN note TEXT CHECK (note <> '');
                CREATE SCHEMA app CREATE TABLE t (id INT PRIMARY KEY) CREATE INDEX ON t(id);
                CREATE DOMAIN posint AS INT CHECK (VALUE > 0);
            ",
            expect: &[
                "tags_pkey",
                "tags_project_id_fkey",
                "tags_a_b_key",
                "tags_project_id_idx",
                "tags_label_idx",
                "tags_lower_idx",
                "tag_links_pkey",
                "tag_links_a_b_fkey",
                "tag_links_id_position_key",
                "t_pkey",
                "t_id_idx",
                "posint_check",
            ],
            cases: &[
                ("CREATE INDEX tags_project_id_idx ON tags(project_id);", "デフォルト名と同じ名前でも、名前を書くこと自体を禁止する"),
                ("CREATE UNIQUE INDEX idx_tags_label ON tags(label);", "名前を書けるとデフォルト名（tags_label_idx）以外の名前が入り込む"),
                ("CREATE TABLE t (id UUID CONSTRAINT t_pkey PRIMARY KEY);", "列定義の中で主キー名を指定している"),
                ("CREATE TABLE t (id UUID, CONSTRAINT t_id_key UNIQUE (id));", "テーブル制約として一意制約名を指定している"),
                ("CREATE TABLE t (p UUID CONSTRAINT fk REFERENCES projects(id));", "外部キー名が {table}_{column}_fkey でないと map_sqlx_error が向きを判定できない"),
                ("CREATE TABLE t (n INT CONSTRAINT positive CHECK (n > 0));", "CHECK 制約も種類を問わず名前の指定を禁止する"),
                ("ALTER TABLE tags ADD CONSTRAINT uq UNIQUE (a, b);", "ALTER TABLE で一意制約名を指定している"),
                ("ALTER TABLE tags ADD CONSTRAINT fk FOREIGN KEY (project_id) REFERENCES projects(id);", "ALTER TABLE で外部キー名を指定している"),
                ("ALTER TABLE tags ADD COLUMN note TEXT CONSTRAINT c CHECK (note <> '');", "列の追加時に制約名を指定している"),
                ("CREATE SCHEMA app CREATE TABLE t (id INT CONSTRAINT my_pk PRIMARY KEY);", "CREATE SCHEMA の中のテーブル定義でも主キー名を指定している"),
                ("CREATE SCHEMA app CREATE TABLE t (id INT) CREATE INDEX my_idx ON t(id);", "CREATE SCHEMA の中でもインデックス名を指定している"),
                ("CREATE DOMAIN posint AS INT CONSTRAINT positive CHECK (VALUE > 0);", "ドメインの制約名を指定している"),
                ("ALTER DOMAIN posint ADD CONSTRAINT positive CHECK (VALUE > 0);", "ALTER DOMAIN でドメインの制約名を指定している"),
                ("CREATE FOREIGN TABLE ft (id INT CONSTRAINT c CHECK (id > 0)) SERVER s;", "外部テーブルの制約名を指定している"),
            ],
        },
        CaseSet {
            rule: Rule::InheritedName,
            conforming: "
                CREATE TABLE tags (id UUID PRIMARY KEY, a INT CHECK (a > 0), label TEXT);
                CREATE TABLE labels (id UUID PRIMARY KEY, a INT CHECK (a > 0), label TEXT);
                ALTER TABLE labels ADD UNIQUE (label);
            ",
            expect: &["tags_a_check", "labels_pkey", "labels_a_check", "labels_label_key"],
            cases: &[
                ("CREATE TABLE labels (LIKE tags INCLUDING ALL);", "labels に CHECK 制約 tags_a_check が付き、labels_ で始まらない"),
                ("CREATE TABLE marks () INHERITS (tags);", "marks に親の CHECK 制約名 tags_a_check が付く"),
                ("ALTER TABLE marks INHERIT tags;", "子テーブルに親と同じ名前の CHECK 制約（tags_a_check）が必要になり、子に親の名前が入り込む"),
                ("CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (1) TO (10);", "p1 に親の制約名（p_a_check / p_r_fkey）が付き、map_sqlx_error が外部キーの向きを判定できない"),
                ("ALTER TABLE p ATTACH PARTITION p1 FOR VALUES FROM (1) TO (10);", "p1 に親の外部キー名 p_r_fkey が複製される（親に CHECK 制約があれば同名の制約も p1 に必要になる）"),
                ("ALTER TABLE tags ADD UNIQUE USING INDEX tags_label_idx;", "制約がインデックス名（_idx）を引き継ぎ、一意制約のデフォルト名（_key）にならない"),
                ("ALTER TABLE tags ADD PRIMARY KEY USING INDEX tags_label_idx;", "制約がインデックス名（_idx）を引き継ぎ、主キーのデフォルト名（_pkey）にならない"),
            ],
        },
        CaseSet {
            rule: Rule::Unanalyzable,
            conforming: "CREATE TABLE tags (id UUID PRIMARY KEY);",
            expect: &["tags_pkey"],
            cases: &[
                ("CREATE TABLE (;", "解析できない SQL は検査できないため通さない"),
                ("DO $$ BEGIN NULL; END $$;", "本体が文字列で、実行時に組み立てた SQL も実行できるため静的に判定できない"),
                ("CREATE FUNCTION f() RETURNS void LANGUAGE plpgsql AS $$ BEGIN EXECUTE 'CREATE INDEX idx_x ON tags(id)'; END $$;", "本体が文字列で、SELECT f() で呼ぶと名前付きのインデックスを作れる"),
                ("CREATE OR REPLACE FUNCTION f() RETURNS void LANGUAGE sql AS $$ SELECT 1 $$;", "LANGUAGE sql でも本体は文字列のため検査できない"),
                ("CREATE PROCEDURE p() LANGUAGE sql AS $$ CREATE INDEX idx_x ON tags(id) $$;", "本体が文字列で、CALL p() で呼ぶと名前付きのインデックスを作れる"),
            ],
        },
        CaseSet {
            rule: Rule::Rename,
            conforming: "
                CREATE TABLE tags (id UUID PRIMARY KEY, label TEXT);
                ALTER TABLE tags ALTER COLUMN label SET NOT NULL;
            ",
            expect: &["tags_pkey"],
            cases: &[
                ("ALTER TABLE steps RENAME TO stages;", "テーブル名を変えても steps_pkey などの名前は付け直されず、古いテーブル名が残る"),
                ("ALTER TABLE steps RENAME COLUMN position TO sort_order;", "列名を変えても steps_trial_id_position_key は古い列名のまま残る"),
                ("ALTER TABLE steps RENAME CONSTRAINT steps_trial_id_position_key TO uq_steps;", "制約名をデフォルト名以外に変えてしまう"),
                ("ALTER INDEX projects_name_idx RENAME TO uq_projects;", "インデックス名をデフォルト名以外に変えてしまう"),
                ("ALTER DOMAIN posint RENAME CONSTRAINT posint_check TO positive;", "ドメインの制約名をデフォルト名以外に変えてしまう"),
            ],
        },
    ];

    fn rules(sql: &str) -> Vec<Rule> {
        check_sql("test.sql", sql)
            .into_iter()
            .map(|v| v.rule)
            .collect()
    }

    /// conforming は違反なし、cases はそれぞれ rule の違反になる
    #[test]
    fn test_case_sets_detect_expected_rules() {
        for set in CASE_SETS {
            assert_eq!(
                rules(set.conforming),
                vec![],
                "{:?} の conforming",
                set.rule
            );
            for (sql, why) in set.cases {
                assert_eq!(rules(sql), vec![set.rule], "{:?}（{why}）: {sql}", set.rule);
            }
        }
    }

    /// conforming を使い捨て DB に適用すると、PostgreSQL が expect のデフォルト名を付ける
    ///
    /// 「名前を書かなければ規約どおりの名前になる」という規約の前提を、実際の PostgreSQL で確認する。
    #[sqlx::test(migrations = "./migrations")]
    async fn test_case_sets_conforming_produce_expected_names(pool: PgPool) {
        for set in CASE_SETS {
            let mut tx = pool.begin().await.unwrap();
            sqlx::raw_sql(set.conforming)
                .execute(&mut *tx)
                .await
                .unwrap_or_else(|e| panic!("{:?} の conforming を適用できない: {e}", set.rule));
            let names: Vec<String> = sqlx::query_scalar(
                "SELECT indexname::text FROM pg_indexes
                 WHERE schemaname NOT IN ('pg_catalog', 'information_schema')
                 UNION
                 SELECT c.conname::text FROM pg_constraint c
                 JOIN pg_namespace n ON n.oid = c.connamespace
                 WHERE n.nspname NOT IN ('pg_catalog', 'information_schema')",
            )
            .fetch_all(&mut *tx)
            .await
            .unwrap();
            for name in set.expect {
                assert!(
                    names.iter().any(|n| n == name),
                    "{:?}: {name} が作られていない",
                    set.rule
                );
            }
            tx.rollback().await.unwrap();
        }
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

    /// 違反の位置と、その SQL での期待する「行:列」
    const LOCATION_CASES: &[(&str, &str)] = &[
        // 制約の名前の指定は、その制約の位置
        (
            "CREATE TABLE a (\n  id INT,\n  CONSTRAINT named UNIQUE (id)\n);",
            "3:3",
        ),
        (
            "CREATE TABLE a (\n  id INT CONSTRAINT pk PRIMARY KEY\n);",
            "2:10",
        ),
        (
            "ALTER TABLE t\n  ADD COLUMN n INT,\n  ADD CONSTRAINT c CHECK (n > 0);",
            "3:7",
        ),
        // 位置情報を持たない文は、コメントを読み飛ばした文の先頭
        ("-- コメント\n\nCREATE INDEX idx_x ON t(id);", "3:1"),
        // 解析エラーは、最初に失敗した文の先頭
        (
            "SELECT 1;\n\n-- コメント\nCREATE TABLE (;\nSELECT 2;",
            "4:1",
        ),
        (
            "SELECT ';';\nDO $$ BEGIN NULL; END $$;\nCREATE TABL x ();",
            "3:1",
        ),
    ];

    #[test]
    fn test_violation_locations() {
        for (sql, expected) in LOCATION_CASES {
            let vs = check_sql("test.sql", sql);
            let locs: Vec<String> = vs
                .iter()
                .map(|v| format!("{}:{}", v.loc.line, v.loc.col))
                .collect();
            assert_eq!(locs, vec![expected.to_string()], "{sql}");
        }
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
