//! 環境変数で設定可能な値のグローバル定数
//!
//! システムで利用する環境変数を一元管理し、
//! 設定すべき環境変数を明確にする。
//!
//! 新しい環境変数を追加する場合:
//! 1. `Env` struct にフィールドを追加
//! 2. `load()` 関数内で環境変数を読み込む処理を追加
//!
//! ## 環境変数一覧
//!
//! | 変数名 | 必須 | デフォルト | 説明 |
//! |--------|------|------------|------|
//! | DATABASE_URL | Yes | - | PostgreSQL 接続URL |
//! | SERVER_PORT | No | 8080 | サーバーのポート番号 |
//! | FIREBASE_PROJECT_ID | Yes | - | Firebase の project ID（ID トークンの `iss`・`aud` の検証に使う） |
//! | FIREBASE_AUTH_EMULATOR_HOST | No | - | 設定すると署名なしのエミュレーターのトークンを受け入れる。project ID が `demo-` で始まるときにだけ有効 |

use std::sync::OnceLock;

/// 環境変数から読み込む設定値
#[derive(Debug, Clone)]
pub struct Env {
    /// PostgreSQL 接続URL
    /// 環境変数: DATABASE_URL（必須）
    pub database_url: String,

    /// サーバーのポート番号
    /// 環境変数: SERVER_PORT（オプション、デフォルト: 8080）
    pub server_port: u16,

    /// Firebase の project ID
    /// 環境変数: FIREBASE_PROJECT_ID（必須）
    pub firebase_project_id: String,

    /// Firebase Auth エミュレーターのトークン（署名なし）を受け入れるモード
    /// 環境変数: FIREBASE_AUTH_EMULATOR_HOST（オプション。設定されていて空でなければ有効）
    ///
    /// project ID が `demo-` で始まらない場合は、有効にしても署名なしのトークンは受け入れない。
    pub firebase_auth_emulator: bool,
}

/// 環境変数読み込みエラー
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// 必須の環境変数が設定されていない
    MissingEnv { name: &'static str },
    /// 環境変数の値が不正
    InvalidValue { name: &'static str },
}

static ENV: OnceLock<Env> = OnceLock::new();

/// 環境変数設定を取得する
///
/// # Panics
/// `load()` が呼び出される前に呼び出すとパニックする。
pub fn get() -> &'static Env {
    ENV.get()
        .expect("Env is not initialized. Call constant::env::load() first.")
}

/// 環境変数を読み込み、グローバル定数を初期化する
///
/// 既に初期化済みの場合は何もしない（冪等）。
pub fn load() -> Result<(), LoadError> {
    // 既に初期化済みなら何もしない
    if ENV.get().is_some() {
        return Ok(());
    }

    // DATABASE_URL（必須）
    let database_url = std::env::var("DATABASE_URL").map_err(|_| LoadError::MissingEnv {
        name: "DATABASE_URL",
    })?;

    // SERVER_PORT（オプション、デフォルト: 8080）
    let server_port = match std::env::var("SERVER_PORT") {
        Ok(port_str) => port_str
            .parse::<u16>()
            .map_err(|_| LoadError::InvalidValue {
                name: "SERVER_PORT",
            })?,
        Err(_) => 8080,
    };

    // FIREBASE_PROJECT_ID（必須）
    let firebase_project_id =
        std::env::var("FIREBASE_PROJECT_ID").map_err(|_| LoadError::MissingEnv {
            name: "FIREBASE_PROJECT_ID",
        })?;
    if firebase_project_id.is_empty() {
        return Err(LoadError::InvalidValue {
            name: "FIREBASE_PROJECT_ID",
        });
    }

    // FIREBASE_AUTH_EMULATOR_HOST（オプション）
    let firebase_auth_emulator =
        std::env::var("FIREBASE_AUTH_EMULATOR_HOST").is_ok_and(|host| !host.is_empty());

    let env = Env {
        database_url,
        server_port,
        firebase_project_id,
        firebase_auth_emulator,
    };

    // 競合する可能性があるので、エラーは無視（別スレッドで初期化済み）
    let _ = ENV.set(env);

    Ok(())
}
