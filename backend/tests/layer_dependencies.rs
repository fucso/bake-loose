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
const PRESENTATION_ALLOWED: &[&[&str]] = &[
    &["presentation"],
    &["use_case"],
    &["domain"],
    &["repository", "PgUnitOfWork"],
    &["ports", "trial_repository", "TrialScope"],
    &["ports", "TrialScope"],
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

    fn rules(rel: &str, src: &str) -> Vec<(usize, &'static str)> {
        check_source(rel, src, &externals())
            .expect("解析できる")
            .into_iter()
            .map(|v| (v.line, v.rule))
            .collect()
    }

    #[test]
    fn domain_allows_std_serde_uuid_and_domain() {
        let src = "use std::fmt;\nuse serde::Serialize;\nuse uuid::Uuid;\nuse crate::domain::models::trial::Trial;\nuse super::*;\n";
        assert!(rules("domain/models/x.rs", src).is_empty());
    }

    #[test]
    fn domain_rejects_other_crates_and_layers() {
        let src = "use thiserror::Error;\nuse crate::ports::SortDirection;\n";
        assert_eq!(
            rules("domain/models/x.rs", src),
            vec![(1, RULE_DOMAIN), (2, RULE_DOMAIN)]
        );
    }

    #[test]
    fn domain_rejects_nested_group_members() {
        let src = "use crate::domain::models::x;\nuse crate::{domain::a, repository::b};\n";
        assert_eq!(rules("domain/x.rs", src), vec![(2, RULE_DOMAIN)]);
    }

    #[test]
    fn domain_rejects_inline_external_paths() {
        let src = "fn f(_: sqlx::PgPool) {}\nfn g() { let _ = thiserror::Error; }\n";
        assert_eq!(
            rules("domain/x.rs", src),
            vec![(1, RULE_DOMAIN), (2, RULE_DOMAIN)]
        );
    }

    #[test]
    fn domain_does_not_flag_local_names_that_look_like_crates() {
        let src = "use TrialStatus::*;\nenum TrialStatus { A }\n";
        assert!(rules("domain/x.rs", src).is_empty());
    }

    #[test]
    fn domain_allows_relative_pub_use_of_child_mod() {
        let src = "pub mod trial;\npub use trial::Trial;\n";
        assert!(rules("domain/models.rs", src).is_empty());
    }

    #[test]
    fn chrono_allowed_only_in_timezone() {
        let src = "use chrono::DateTime;\n";
        assert!(rules("domain/timezone.rs", src).is_empty());
        assert_eq!(rules("domain/models/x.rs", src), vec![(1, RULE_CHRONO)]);
    }

    #[test]
    fn chrono_inline_path_is_detected() {
        let src = "fn f() {\n    let _ = chrono::Duration::hours(1);\n}\n";
        assert_eq!(rules("domain/actions/x.rs", src), vec![(2, RULE_CHRONO)]);
    }

    #[test]
    fn chrono_is_free_outside_domain() {
        let src = "use chrono::{DateTime, FixedOffset};\n";
        assert!(rules("use_case/trial/x.rs", src).is_empty());
    }

    #[test]
    fn repository_models_are_internal_to_repository() {
        let src = "use crate::repository::models::trial_row::TrialRow;\n";
        assert!(rules("repository/trial_repo.rs", src).is_empty());
        assert_eq!(
            rules("use_case/x.rs", src),
            vec![(1, RULE_REPOSITORY_MODELS), (1, RULE_USE_CASE)]
        );
        assert_eq!(
            rules("presentation/x.rs", src),
            vec![(1, RULE_PRESENTATION), (1, RULE_REPOSITORY_MODELS)]
        );
        assert_eq!(
            rules("domain/x.rs", src),
            vec![(1, RULE_DOMAIN), (1, RULE_REPOSITORY_MODELS)]
        );
    }

    #[test]
    fn repository_models_inline_path_and_group_are_detected() {
        let src = "use crate::repository::{models::x, PgUnitOfWork};\nfn f() { let _ = crate::repository::models::y::z(); }\n";
        assert_eq!(
            rules("presentation/x.rs", src),
            vec![
                (1, RULE_PRESENTATION),
                (1, RULE_REPOSITORY_MODELS),
                (2, RULE_PRESENTATION),
                (2, RULE_REPOSITORY_MODELS)
            ]
        );
    }

    #[test]
    fn repository_other_modules_are_not_models() {
        let src = "use crate::repository::PgUnitOfWork;\n";
        assert!(rules("presentation/x.rs", src).is_empty());
    }

    #[test]
    fn from_raw_is_not_restricted_by_name() {
        let src = "fn f() { let _ = Project::from_raw(a, b); }\n";
        assert!(rules("use_case/x.rs", src).is_empty());
    }

    #[test]
    fn use_case_depends_only_on_domain_and_ports() {
        let ok = "use crate::domain::models::trial::Trial;\nuse crate::ports::UnitOfWork;\nuse crate::use_case::trial::x;\nuse sqlx::PgPool;\n";
        assert!(rules("use_case/trial/x.rs", ok).is_empty());
        let ng = "use crate::repository::PgUnitOfWork;\nuse crate::presentation::graphql::x;\nuse crate::infrastructure::database::y;\n";
        assert_eq!(
            rules("use_case/trial/x.rs", ng),
            vec![(1, RULE_USE_CASE), (2, RULE_USE_CASE), (3, RULE_USE_CASE)]
        );
    }

    #[test]
    fn ports_depend_only_on_domain_and_ban_sqlx_axum() {
        let ok = "use crate::domain::models::trial::Trial;\nuse crate::ports::error::RepositoryError;\nuse async_trait::async_trait;\n";
        assert!(rules("ports/x.rs", ok).is_empty());
        let ng = "use crate::use_case::trial::x;\nuse sqlx::PgPool;\nuse axum::Router;\n";
        assert_eq!(
            rules("ports/x.rs", ng),
            vec![(1, RULE_PORTS), (2, RULE_PORTS), (3, RULE_PORTS)]
        );
    }

    #[test]
    fn ports_ban_applies_to_inline_paths() {
        let src = "fn f(p: sqlx::PgPool) {}\n";
        assert_eq!(rules("ports/x.rs", src), vec![(1, RULE_PORTS)]);
    }

    #[test]
    fn infrastructure_must_not_use_crate() {
        let ok = "use sqlx::PgPool;\nuse super::x;\n";
        assert!(rules("infrastructure/database.rs", ok).is_empty());
        let ng =
            "use crate::ports::error::RepositoryError;\nfn f() { let _ = crate::domain::x(); }\n";
        assert_eq!(
            rules("infrastructure/database.rs", ng),
            vec![(1, RULE_INFRASTRUCTURE), (2, RULE_INFRASTRUCTURE)]
        );
    }

    #[test]
    fn presentation_allows_listed_paths_only() {
        let ok = "use crate::use_case::trial::get_trial;\nuse crate::domain::models::trial::Trial;\nuse crate::presentation::graphql::common::parse_uuid;\nuse crate::repository::PgUnitOfWork;\nuse crate::ports::trial_repository::TrialScope;\n";
        assert!(rules("presentation/graphql/x.rs", ok).is_empty());
        let ng = "use crate::repository::trial_repo::TrialRepo;\nuse crate::ports::UnitOfWork;\nuse crate::infrastructure::database::connect;\n";
        assert_eq!(
            rules("presentation/graphql/x.rs", ng),
            vec![
                (1, RULE_PRESENTATION),
                (2, RULE_PRESENTATION),
                (3, RULE_PRESENTATION)
            ]
        );
    }

    #[test]
    fn cfg_test_items_are_ignored() {
        let src = "#[cfg(test)]\nmod tests {\n    use crate::repository::x;\n    fn f() { Step::from_raw(a); }\n}\n#[cfg(test)]\nuse crate::repository::y;\nimpl A {\n    #[cfg(test)]\n    fn t() { Step::from_raw(a); }\n}\n";
        assert!(rules("use_case/x.rs", src).is_empty());
    }

    #[test]
    fn non_test_cfg_is_still_checked() {
        let src = "#[cfg(not(test))]\nuse crate::repository::y;\n";
        assert_eq!(rules("use_case/x.rs", src), vec![(2, RULE_USE_CASE)]);
    }

    #[test]
    fn violation_is_formatted_as_file_line_rule_reason() {
        let v = check_source(
            "use_case/x.rs",
            "\nuse crate::repository::y;\n",
            &externals(),
        )
        .unwrap();
        assert_eq!(
            v[0].to_string(),
            "src/use_case/x.rs:2  [use-case-deps] `crate::repository::y`: use_case は domain と ports にだけ依存する"
        );
    }

    #[test]
    fn pub_crate_visibility_is_not_a_dependency() {
        let src = "pub(crate) fn f() {}\npub(crate) struct S;\n";
        assert!(rules("use_case/x.rs", src).is_empty());
        assert!(rules("infrastructure/x.rs", src).is_empty());
    }

    #[test]
    fn files_outside_layers_are_skipped() {
        assert!(rules("main.rs", "use crate::repository::x;\n").is_empty());
        assert!(rules("constant/env.rs", "use crate::repository::x;\n").is_empty());
    }
}
