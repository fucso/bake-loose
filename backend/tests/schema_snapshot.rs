use std::path::PathBuf;

use async_graphql::{EmptySubscription, Schema};
use bake_loose::presentation::graphql::schema::{MutationRoot, QueryRoot};

const UPDATE_ENV: &str = "UPDATE_SCHEMA_SNAPSHOT";

fn snapshot_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/schema.graphql")
}

fn current_sdl() -> String {
    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .finish()
    .sdl()
}

fn line_diff(expected: &str, actual: &str) -> String {
    let a: Vec<&str> = expected.lines().collect();
    let b: Vec<&str> = actual.lines().collect();
    let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let (mut i, mut j) = (0, 0);
    let mut out = String::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push_str(&format!("+ {}\n", b[j]));
            j += 1;
        } else {
            out.push_str(&format!("- {}\n", a[i]));
            i += 1;
        }
    }
    out
}

#[test]
fn graphql_schema_matches_snapshot() {
    let path = snapshot_path();
    let actual = current_sdl();

    if std::env::var_os(UPDATE_ENV).is_some() {
        std::fs::write(&path, &actual).expect("failed to write the schema snapshot");
        return;
    }

    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    if expected != actual {
        panic!(
            "GraphQL schema differs from the snapshot ({}).\n\
             Differences (- snapshot, + current):\n{}\n\
             If the change is intended, regenerate the snapshot and commit it:\n  \
             {}=1 cargo test --test schema_snapshot",
            path.display(),
            line_diff(&expected, &actual),
            UPDATE_ENV
        );
    }
}
