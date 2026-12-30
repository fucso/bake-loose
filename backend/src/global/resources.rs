use std::future::Future;
use std::sync::{Arc, OnceLock};

use sqlx::PgPool;

use crate::infrastructure::firebase_auth::TokenVerifier;

#[derive(Clone)]
pub struct Resources {
    pub pool: PgPool,
    pub token_verifier: Arc<TokenVerifier>,
}

static RESOURCES: OnceLock<Resources> = OnceLock::new();

// テストは同じプロセスの中で並行に動くので、テストごとの値は static ではなくタスクローカルで渡す。
// tokio のタスクローカルは、`tokio::spawn` した別のタスクには引き継がれない
tokio::task_local! {
    static SCOPED: Resources;
}

pub(super) fn set(resources: Resources) {
    // 初期化済みなら、最初の値を使い続ける
    let _ = RESOURCES.set(resources);
}

pub fn pool() -> PgPool {
    current().pool
}

pub fn token_verifier() -> Arc<TokenVerifier> {
    current().token_verifier
}

/// `f` の中の [`pool`] と [`token_verifier`] が `resources` を返すようにする
pub async fn scope<F: Future>(resources: Resources, f: F) -> F::Output {
    SCOPED.scope(resources, f).await
}

fn current() -> Resources {
    SCOPED.try_with(Clone::clone).unwrap_or_else(|_| {
        RESOURCES
            .get()
            .expect("Resources are not initialized. Call global::init() first.")
            .clone()
    })
}
