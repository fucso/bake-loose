//! 設定が足りないときに、サーバーが足りない変数の名前を出して起動に失敗することを確かめる

use std::process::{Command, Output};

/// 親プロセスの環境変数を引き継がずに、サーバーを起動して終了まで待つ
fn run_server(envs: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bake-loose"))
        .env_clear()
        .envs(envs.iter().copied())
        .output()
        .expect("Failed to run the server binary")
}

fn assert_fails_with_missing_env(output: Output, name: &str) {
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.status.success(), "起動に失敗する: {log}");
    let expected = format!("Required environment variable '{name}' is not set");
    assert!(log.contains(&expected), "{log}");
}

#[test]
fn test_fails_to_start_without_database_url() {
    assert_fails_with_missing_env(run_server(&[]), "DATABASE_URL");
}

#[test]
fn test_fails_to_start_without_firebase_project_id() {
    let output = run_server(&[("DATABASE_URL", "postgres://localhost/unused")]);
    assert_fails_with_missing_env(output, "FIREBASE_PROJECT_ID");
}
