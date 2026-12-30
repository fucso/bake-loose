//! 層の依存規約の静的検査
//!
//! `backend/src` の `use` とパスを `syn` で解析し、層の依存規約を検査する。
//! `#[cfg(test)]` の項目と、`#[cfg(test)] mod x;` で宣言されたファイルは対象外。
//! DB には接続しない。
//!
//! 違反は `ファイル:行  [規約] 理由` の形で一覧する。
//!
//! 解析できないもの: マクロ呼び出しの引数のうち式として解釈できないもの、
//! 属性（`#[derive(...)]` など）の中のパス。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Item, ItemUse, UseTree};

const RULE_DOMAIN: &str = "domain-deps";
const RULE_CHRONO: &str = "chrono-only-timezone";
const RULE_REPOSITORY_MODELS: &str = "repository-models-internal";
const RULE_USE_CASE: &str = "use-case-deps";
const RULE_PORTS: &str = "ports-deps";
const RULE_INFRASTRUCTURE: &str = "infrastructure-no-crate";
const RULE_PRESENTATION: &str = "presentation-deps";

/// domain が依存してよい外部クレート（chrono は RULE_CHRONO が別に見る）
const DOMAIN_EXTERNAL: &[&str] = &["std", "core", "alloc", "serde", "uuid", "chrono"];

/// ports が使ってはならない外部クレート
const PORTS_FORBIDDEN: &[&str] = &["sqlx", "axum"];

/// presentation が依存してよい `crate::` 配下のパス（接頭辞一致）
///
/// `ports::scope` は、presentation が組み立てて use_case に渡す scope 型（`TrialScope` など）の置き場。
/// scope を増やしてもここは変えない。それ以外の個別のパスを足すときは、
/// 層の境界の例外が増えることを意味する。
/// `global` は、サーバーのライフサイクルで持つもの（接続プールなど）の置き場。
const PRESENTATION_ALLOWED: &[&[&str]] = &[
    &["presentation"],
    &["use_case"],
    &["domain"],
    &["global"],
    &["repository", "PgUnitOfWork"],
    &["ports", "scope"],
];

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Violation {
    file: String,
    line: usize,
    rule: &'static str,
    reason: String,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}  [{}] {}",
            self.file, self.line, self.rule, self.reason
        )
    }
}

/// ソース中に現れた 1 つのパス参照
#[derive(Debug)]
struct PathRef {
    segments: Vec<String>,
    line: usize,
}

#[derive(Default)]
struct Collector {
    refs: Vec<PathRef>,
}

fn is_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let tokens = attr
            .meta
            .require_list()
            .map(|list| list.tokens.to_string())
            .unwrap_or_default();
        let words: Vec<&str> = tokens
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .collect();
        words.contains(&"test") && !words.contains(&"not")
    })
}

fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

fn flatten_use_tree(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Vec<PathRef>) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten_use_tree(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            let ident = n.ident.to_string();
            let mut segments = prefix.clone();
            // `use a::b::{self}` は `a::b` を指す
            if ident != "self" {
                segments.push(ident);
            }
            out.push(PathRef {
                segments,
                line: n.ident.span().start().line,
            });
        }
        UseTree::Rename(r) => {
            let ident = r.ident.to_string();
            let mut segments = prefix.clone();
            if ident != "self" {
                segments.push(ident);
            }
            out.push(PathRef {
                segments,
                line: r.ident.span().start().line,
            });
        }
        UseTree::Glob(g) => {
            let mut segments = prefix.clone();
            segments.push("*".to_string());
            out.push(PathRef {
                segments,
                line: g.star_token.spans[0].start().line,
            });
        }
        UseTree::Group(g) => {
            for t in &g.items {
                flatten_use_tree(t, prefix, out);
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item(&mut self, item: &'ast Item) {
        if is_cfg_test(item_attrs(item)) {
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        let attrs = match item {
            syn::ImplItem::Const(i) => &i.attrs,
            syn::ImplItem::Fn(i) => &i.attrs,
            syn::ImplItem::Type(i) => &i.attrs,
            _ => &[][..],
        };
        if !is_cfg_test(attrs) {
            visit::visit_impl_item(self, item);
        }
    }

    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        let attrs = match item {
            syn::TraitItem::Const(i) => &i.attrs,
            syn::TraitItem::Fn(i) => &i.attrs,
            syn::TraitItem::Type(i) => &i.attrs,
            _ => &[][..],
        };
        if !is_cfg_test(attrs) {
            visit::visit_trait_item(self, item);
        }
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        flatten_use_tree(&item.tree, &mut Vec::new(), &mut self.refs);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        if let Some(first) = path.segments.first() {
            self.refs.push(PathRef {
                segments: path.segments.iter().map(|s| s.ident.to_string()).collect(),
                line: first.ident.span().start().line,
            });
        }
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        // `vec![..]` や `format!(..)` のように引数が式の列なら中も見る
        let parsed = mac
            .parse_body_with(syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated);
        if let Ok(exprs) = parsed {
            for expr in &exprs {
                self.visit_expr(expr);
            }
        }
        visit::visit_macro(self, mac);
    }
}

/// `src` からの相対パス（`/` 区切り）が属する層。層に属さないファイルは `None`
fn layer_of(rel: &str) -> Option<&str> {
    let first = rel.split('/').next()?;
    let layer = first.strip_suffix(".rs").unwrap_or(first);
    match layer {
        "domain" | "use_case" | "ports" | "repository" | "infrastructure" | "presentation" => {
            Some(layer)
        }
        _ => None,
    }
}

/// 1 ファイルのソースを検査する。`rel` は `src` からの相対パス
///
/// `externals` は Cargo.toml の `[dependencies]` のクレート名（`-` は `_`）。
/// パスの先頭がこれに当たるものを外部クレートへの依存とみなす
fn check_source(
    rel: &str,
    src: &str,
    externals: &BTreeSet<String>,
) -> Result<Vec<Violation>, syn::Error> {
    let Some(layer) = layer_of(rel) else {
        return Ok(Vec::new());
    };
    let file = syn::parse_file(src)?;
    let mut collector = Collector::default();
    // ファイル先頭の `#![cfg(test)]` はファイル全体がテスト
    if is_cfg_test(&file.attrs) {
        return Ok(Vec::new());
    }
    collector.visit_file(&file);

    let mut violations = Vec::new();
    let mut push = |line: usize, rule: &'static str, reason: String| {
        violations.push(Violation {
            file: format!("src/{rel}"),
            line,
            rule,
            reason,
        });
    };

    for r in &collector.refs {
        // `pub(crate)` の `crate` は依存ではない
        if r.segments == ["crate"] {
            continue;
        }
        let first = r.segments[0].as_str();
        let path_text = r.segments.join("::");

        // crate:: 配下のどの層を指しているか
        let crate_target = (first == "crate").then(|| r.segments.get(1).map(String::as_str));
        // 先頭が Cargo.toml の依存クレートか（`use` でも式・型の中のパスでも）
        let is_extern = externals.contains(first);

        // chrono は domain/timezone.rs でだけ使う
        if layer == "domain" && first == "chrono" && rel != "domain/timezone.rs" {
            push(
                r.line,
                RULE_CHRONO,
                format!("`{path_text}`: chrono は domain/timezone.rs でだけ使う"),
            );
        }

        // repository/models は repository 層の中だけから参照する
        if layer != "repository"
            && first == "crate"
            && r.segments.get(1).map(String::as_str) == Some("repository")
            && r.segments.get(2).map(String::as_str) == Some("models")
        {
            push(
                r.line,
                RULE_REPOSITORY_MODELS,
                format!("`{path_text}`: repository/models は repository 層の中だけから参照する"),
            );
        }

        match layer {
            "domain" => {
                if is_extern && !DOMAIN_EXTERNAL.contains(&first) {
                    push(
                        r.line,
                        RULE_DOMAIN,
                        format!("`{path_text}`: domain は std・serde・uuid・crate::domain 以外に依存しない"),
                    );
                }
                if let Some(target) = crate_target {
                    if target != Some("domain") {
                        push(
                            r.line,
                            RULE_DOMAIN,
                            format!("`{path_text}`: domain は std・serde・uuid・crate::domain 以外に依存しない"),
                        );
                    }
                }
            }
            "use_case" => {
                if let Some(target) = crate_target {
                    if !matches!(target, Some("domain" | "ports" | "use_case")) {
                        push(
                            r.line,
                            RULE_USE_CASE,
                            format!("`{path_text}`: use_case は domain と ports にだけ依存する"),
                        );
                    }
                }
            }
            "ports" => {
                if let Some(target) = crate_target {
                    if !matches!(target, Some("domain" | "ports")) {
                        push(
                            r.line,
                            RULE_PORTS,
                            format!("`{path_text}`: ports は domain にだけ依存する"),
                        );
                    }
                }
                if PORTS_FORBIDDEN.contains(&first) {
                    push(
                        r.line,
                        RULE_PORTS,
                        format!("`{path_text}`: ports は sqlx・axum を使わない"),
                    );
                }
            }
            "infrastructure" => {
                if first == "crate" {
                    push(
                        r.line,
                        RULE_INFRASTRUCTURE,
                        format!("`{path_text}`: infrastructure は crate:: に依存しない"),
                    );
                }
            }
            "presentation" if first == "crate" => {
                let rest: Vec<&str> = r.segments[1..].iter().map(String::as_str).collect();
                let allowed = PRESENTATION_ALLOWED
                    .iter()
                    .any(|prefix| rest.starts_with(prefix));
                if !allowed {
                    push(
                        r.line,
                        RULE_PRESENTATION,
                        format!(
                            "`{path_text}`: presentation は use_case と許可リストにだけ依存する"
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    violations.sort();
    violations.dedup();
    Ok(violations)
}

/// `dir` 配下の `.rs` を再帰的に集める
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} を読めない: {e}", dir.display()))
        .map(|e| e.expect("ディレクトリエントリを読めない").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// `file` が宣言する子モジュールのファイルのうち、`want_test` に合うもの
fn child_mod_files(file: &Path, want_test: bool) -> Vec<PathBuf> {
    let src = fs::read_to_string(file).expect("ソースを読めない");
    let parsed =
        syn::parse_file(&src).unwrap_or_else(|e| panic!("{} を解析できない: {e}", file.display()));
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let parent = file.parent().expect("親ディレクトリがある");
    // lib.rs / main.rs / mod.rs は同じディレクトリ、それ以外は同名ディレクトリの下
    let base = if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };

    parsed
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(m) if m.content.is_none() && is_cfg_test(&m.attrs) == want_test => {
                let name = m.ident.to_string();
                [
                    base.join(format!("{name}.rs")),
                    base.join(&name).join("mod.rs"),
                ]
                .into_iter()
                .find(|p| p.exists())
            }
            _ => None,
        })
        .collect()
}

/// `#[cfg(test)] mod x;` で宣言されたファイルと、その子孫
fn test_only_files(src_dir: &Path) -> BTreeSet<PathBuf> {
    let mut all = Vec::new();
    rust_files(src_dir, &mut all);

    let mut excluded = BTreeSet::new();
    let mut stack: Vec<PathBuf> = all
        .iter()
        .flat_map(|file| child_mod_files(file, true))
        .collect();
    while let Some(file) = stack.pop() {
        if excluded.insert(file.clone()) {
            stack.extend(child_mod_files(&file, true));
            stack.extend(child_mod_files(&file, false));
        }
    }
    excluded
}

/// Cargo.toml の `[dependencies]` のクレート名
fn dependency_crates(manifest: &Path) -> BTreeSet<String> {
    let text = fs::read_to_string(manifest).expect("Cargo.toml を読めない");
    let mut in_dependencies = false;
    let mut names = BTreeSet::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
        } else if in_dependencies {
            if let Some((name, _)) = line.split_once('=') {
                names.insert(name.trim().replace('-', "_"));
            }
        }
    }
    names
}

fn check_tree(src_dir: &Path, externals: &BTreeSet<String>) -> Vec<Violation> {
    let excluded = test_only_files(src_dir);
    let mut files = Vec::new();
    rust_files(src_dir, &mut files);

    let mut violations = Vec::new();
    for path in files.iter().filter(|p| !excluded.contains(*p)) {
        let rel = path
            .strip_prefix(src_dir)
            .expect("src 配下")
            .to_string_lossy()
            .replace('\\', "/");
        let src = fs::read_to_string(path).expect("ソースを読めない");
        match check_source(&rel, &src, externals) {
            Ok(v) => violations.extend(v),
            Err(e) => violations.push(Violation {
                file: format!("src/{rel}"),
                line: e.span().start().line,
                rule: "parse",
                reason: format!("解析できない: {e}"),
            }),
        }
    }
    violations.sort();
    violations
}

#[test]
fn src_follows_layer_dependency_rules() {
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let externals = dependency_crates(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"));
    assert!(
        externals.contains("serde") && externals.contains("sqlx"),
        "Cargo.toml から依存クレートを読めていない: {externals:?}"
    );
    let violations = check_tree(&src_dir, &externals);
    assert!(
        violations.is_empty(),
        "層の依存規約の違反が {} 件ある:\n{}",
        violations.len(),
        violations
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[cfg(test)]
mod checker {
    use super::*;

    /// `srcs` は1要素1行のソース。`"\n"` で結合して検査する。
    /// `error` は期待する違反の `(行, 規約)`。違反なしは `None`。
    struct Case {
        name: &'static str,
        file: &'static str,
        srcs: &'static [&'static str],
        error: Option<&'static [(usize, &'static str)]>,
    }

    struct Layer {
        layer: &'static str,
        testcases: &'static [Case],
    }

    const LAYERS: &[Layer] = &[
        Layer {
            layer: "domain",
            testcases: &[
                Case {
                    name: "std・serde・uuid・domain・super は許可",
                    file: "domain/models/x.rs",
                    srcs: &[
                        "use std::fmt;",
                        "use serde::Serialize;",
                        "use uuid::Uuid;",
                        "use crate::domain::models::trial::Trial;",
                        "use super::*;",
                    ],
                    error: None,
                },
                Case {
                    name: "他のクレートと他の層は拒否",
                    file: "domain/models/x.rs",
                    srcs: &["use thiserror::Error;", "use crate::ports::SortDirection;"],
                    error: Some(&[(1, RULE_DOMAIN), (2, RULE_DOMAIN)]),
                },
                Case {
                    name: "ネストしたグループの要素も検査する",
                    file: "domain/x.rs",
                    srcs: &[
                        "use crate::domain::models::x;",
                        "use crate::{domain::a, repository::b};",
                    ],
                    error: Some(&[(2, RULE_DOMAIN)]),
                },
                Case {
                    name: "式・型の中の外部クレートのパスも拒否",
                    file: "domain/x.rs",
                    srcs: &[
                        "fn f(_: sqlx::PgPool) {}",
                        "fn g() { let _ = thiserror::Error; }",
                    ],
                    error: Some(&[(1, RULE_DOMAIN), (2, RULE_DOMAIN)]),
                },
                Case {
                    name: "クレート名に見えるローカル名は対象外",
                    file: "domain/x.rs",
                    srcs: &["use TrialStatus::*;", "enum TrialStatus { A }"],
                    error: None,
                },
                Case {
                    name: "子モジュールの相対 pub use は許可",
                    file: "domain/models.rs",
                    srcs: &["pub mod trial;", "pub use trial::Trial;"],
                    error: None,
                },
            ],
        },
        Layer {
            layer: "chrono",
            testcases: &[
                Case {
                    name: "domain/timezone.rs では許可",
                    file: "domain/timezone.rs",
                    srcs: &["use chrono::DateTime;"],
                    error: None,
                },
                Case {
                    name: "domain の他のファイルでは拒否",
                    file: "domain/models/x.rs",
                    srcs: &["use chrono::DateTime;"],
                    error: Some(&[(1, RULE_CHRONO)]),
                },
                Case {
                    name: "式の中のパスも検出する",
                    file: "domain/actions/x.rs",
                    srcs: &["fn f() {", "    let _ = chrono::Duration::hours(1);", "}"],
                    error: Some(&[(2, RULE_CHRONO)]),
                },
                Case {
                    name: "domain の外では自由",
                    file: "use_case/trial/x.rs",
                    srcs: &["use chrono::{DateTime, FixedOffset};"],
                    error: None,
                },
            ],
        },
        Layer {
            layer: "repository/models",
            testcases: &[
                Case {
                    name: "repository 内からの参照は許可",
                    file: "repository/trial_repo.rs",
                    srcs: &["use crate::repository::models::trial_row::TrialRow;"],
                    error: None,
                },
                Case {
                    name: "use_case からの参照は拒否",
                    file: "use_case/x.rs",
                    srcs: &["use crate::repository::models::trial_row::TrialRow;"],
                    error: Some(&[(1, RULE_REPOSITORY_MODELS), (1, RULE_USE_CASE)]),
                },
                Case {
                    name: "presentation からの参照は拒否",
                    file: "presentation/x.rs",
                    srcs: &["use crate::repository::models::trial_row::TrialRow;"],
                    error: Some(&[(1, RULE_PRESENTATION), (1, RULE_REPOSITORY_MODELS)]),
                },
                Case {
                    name: "domain からの参照は拒否",
                    file: "domain/x.rs",
                    srcs: &["use crate::repository::models::trial_row::TrialRow;"],
                    error: Some(&[(1, RULE_DOMAIN), (1, RULE_REPOSITORY_MODELS)]),
                },
                Case {
                    name: "グループ化した use とインラインのパスも検出する",
                    file: "presentation/x.rs",
                    srcs: &[
                        "use crate::repository::{models::x, PgUnitOfWork};",
                        "fn f() { let _ = crate::repository::models::y::z(); }",
                    ],
                    error: Some(&[
                        (1, RULE_PRESENTATION),
                        (1, RULE_REPOSITORY_MODELS),
                        (2, RULE_PRESENTATION),
                        (2, RULE_REPOSITORY_MODELS),
                    ]),
                },
                Case {
                    name: "repository の他のモジュールは対象外",
                    file: "presentation/x.rs",
                    srcs: &["use crate::repository::PgUnitOfWork;"],
                    error: None,
                },
                Case {
                    name: "from_raw という名前は縛らない",
                    file: "use_case/x.rs",
                    srcs: &["fn f() { let _ = Project::from_raw(a, b); }"],
                    error: None,
                },
            ],
        },
        Layer {
            layer: "use_case",
            testcases: &[
                Case {
                    name: "domain・ports・use_case・外部クレートは許可",
                    file: "use_case/trial/x.rs",
                    srcs: &[
                        "use crate::domain::models::trial::Trial;",
                        "use crate::ports::UnitOfWork;",
                        "use crate::use_case::trial::x;",
                        "use sqlx::PgPool;",
                    ],
                    error: None,
                },
                Case {
                    name: "repository・presentation・infrastructure は拒否",
                    file: "use_case/trial/x.rs",
                    srcs: &[
                        "use crate::repository::PgUnitOfWork;",
                        "use crate::presentation::graphql::x;",
                        "use crate::infrastructure::database::y;",
                    ],
                    error: Some(&[(1, RULE_USE_CASE), (2, RULE_USE_CASE), (3, RULE_USE_CASE)]),
                },
            ],
        },
        Layer {
            layer: "ports",
            testcases: &[
                Case {
                    name: "domain・ports・その他の外部クレートは許可",
                    file: "ports/x.rs",
                    srcs: &[
                        "use crate::domain::models::trial::Trial;",
                        "use crate::ports::error::RepositoryError;",
                        "use async_trait::async_trait;",
                    ],
                    error: None,
                },
                Case {
                    name: "他の層・sqlx・axum は拒否",
                    file: "ports/x.rs",
                    srcs: &[
                        "use crate::use_case::trial::x;",
                        "use sqlx::PgPool;",
                        "use axum::Router;",
                    ],
                    error: Some(&[(1, RULE_PORTS), (2, RULE_PORTS), (3, RULE_PORTS)]),
                },
                Case {
                    name: "式・型の中の sqlx も拒否",
                    file: "ports/x.rs",
                    srcs: &["fn f(p: sqlx::PgPool) {}"],
                    error: Some(&[(1, RULE_PORTS)]),
                },
            ],
        },
        Layer {
            layer: "infrastructure",
            testcases: &[
                Case {
                    name: "外部クレートと super は許可",
                    file: "infrastructure/database.rs",
                    srcs: &["use sqlx::PgPool;", "use super::x;"],
                    error: None,
                },
                Case {
                    name: "use と式の中の crate:: は拒否",
                    file: "infrastructure/database.rs",
                    srcs: &[
                        "use crate::ports::error::RepositoryError;",
                        "fn f() { let _ = crate::domain::x(); }",
                    ],
                    error: Some(&[(1, RULE_INFRASTRUCTURE), (2, RULE_INFRASTRUCTURE)]),
                },
            ],
        },
        Layer {
            layer: "presentation",
            testcases: &[
                Case {
                    name: "許可リストのパスは許可",
                    file: "presentation/graphql/x.rs",
                    srcs: &[
                        "use crate::use_case::trial::get_trial;",
                        "use crate::domain::models::trial::Trial;",
                        "use crate::presentation::graphql::common::parse_uuid;",
                        "use crate::repository::PgUnitOfWork;",
                        "use crate::ports::scope::trial_scope::TrialScope;",
                    ],
                    error: None,
                },
                Case {
                    name: "global の参照は許可",
                    file: "presentation/graphql/context.rs",
                    srcs: &["fn f() { let _ = crate::global::pool(); }"],
                    error: None,
                },
                Case {
                    name: "ports::scope 配下は scope が増えても許可",
                    file: "presentation/graphql/x.rs",
                    srcs: &[
                        "use crate::ports::scope::project_scope::ProjectScope;",
                        "use crate::ports::scope::trial_scope::TrialScope;",
                    ],
                    error: None,
                },
                Case {
                    name: "許可リスト外のパスは拒否",
                    file: "presentation/graphql/x.rs",
                    srcs: &[
                        "use crate::repository::trial_repo::TrialRepo;",
                        "use crate::ports::UnitOfWork;",
                        "use crate::ports::trial_repository::TrialRepository;",
                        "use crate::infrastructure::database::connect;",
                    ],
                    error: Some(&[
                        (1, RULE_PRESENTATION),
                        (2, RULE_PRESENTATION),
                        (3, RULE_PRESENTATION),
                        (4, RULE_PRESENTATION),
                    ]),
                },
            ],
        },
        Layer {
            layer: "cfg(test)",
            testcases: &[
                Case {
                    name: "#[cfg(test)] のモジュール・use・メソッドは対象外",
                    file: "use_case/x.rs",
                    srcs: &[
                        "#[cfg(test)]",
                        "mod tests {",
                        "    use crate::repository::x;",
                        "    fn f() { crate::repository::models::x::f(); }",
                        "}",
                        "#[cfg(test)]",
                        "use crate::repository::y;",
                        "impl A {",
                        "    #[cfg(test)]",
                        "    fn t() { crate::repository::models::x::f(); }",
                        "}",
                    ],
                    error: None,
                },
                Case {
                    name: "#[cfg(not(test))] は検査する",
                    file: "use_case/x.rs",
                    srcs: &["#[cfg(not(test))]", "use crate::repository::y;"],
                    error: Some(&[(2, RULE_USE_CASE)]),
                },
            ],
        },
        Layer {
            layer: "pub(crate)",
            testcases: &[
                Case {
                    name: "use_case の pub(crate) は依存ではない",
                    file: "use_case/x.rs",
                    srcs: &["pub(crate) fn f() {}", "pub(crate) struct S;"],
                    error: None,
                },
                Case {
                    name: "infrastructure の pub(crate) は依存ではない",
                    file: "infrastructure/x.rs",
                    srcs: &["pub(crate) fn f() {}", "pub(crate) struct S;"],
                    error: None,
                },
            ],
        },
        Layer {
            layer: "層の外",
            testcases: &[
                Case {
                    name: "main.rs は対象外",
                    file: "main.rs",
                    srcs: &["use crate::repository::x;"],
                    error: None,
                },
                Case {
                    name: "global は対象外",
                    file: "global/env.rs",
                    srcs: &["use crate::repository::x;"],
                    error: None,
                },
            ],
        },
    ];

    fn externals() -> BTreeSet<String> {
        [
            "serde",
            "uuid",
            "chrono",
            "sqlx",
            "axum",
            "thiserror",
            "async_trait",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn layer_rules() {
        let externals = externals();
        let mut failures = Vec::new();
        for Layer { layer, testcases } in LAYERS {
            for case in *testcases {
                let src = case.srcs.join("\n");
                let actual: Vec<(usize, &str)> = check_source(case.file, &src, &externals)
                    .unwrap_or_else(|e| panic!("[{layer}] {}: 解析できない: {e}", case.name))
                    .into_iter()
                    .map(|v| (v.line, v.rule))
                    .collect();
                let expected = case.error.unwrap_or(&[]);
                if actual != expected {
                    failures.push(format!(
                        "[{layer}] {} ({}): expected {expected:?}, actual {actual:?}",
                        case.name, case.file
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn violation_is_formatted_as_file_line_rule_reason() {
        let src = ["", "use crate::repository::y;"].join("\n");
        let v = check_source("use_case/x.rs", &src, &externals()).unwrap();
        assert_eq!(
            v[0].to_string(),
            "src/use_case/x.rs:2  [use-case-deps] `crate::repository::y`: use_case は domain と ports にだけ依存する"
        );
    }
}
