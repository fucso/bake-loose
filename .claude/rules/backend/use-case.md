---
paths: backend/src/use_case/**/*.rs
---

# Use Case Layer

- 依存は domain と ports だけ。`cargo test`（`backend/tests/layer_dependencies.rs`）が検査する。
- ビジネスロジックと入力バリデーションは domain の Action に任せる。ここに書くのは、DB への問い合わせが要る検証（重複チェックなど。Action を呼ぶ前に行う）と、Action の呼び出しと、永続化の流れだけ。
- リポジトリは `UnitOfWork` 経由で使う。個別のリポジトリを引数で受け取らない。

## 認証

- use_case は呼び出し元の `Accessor` を受け取る。`ensure_user` は呼び出し元を特定する側なので受け取らない。
- ログインが必要な use_case は、最初に `accessor_validator::require_login` を呼び、戻り値の `User` の ID を使う。
- ブラウザID が要る use_case は `accessor_validator::require_browser_id` を呼ぶ。

## トランザクション

- 書き込みでは、`begin()` を `save` の直前に呼ぶ。find と Action はトランザクションの外で行う。読み取り専用では `begin()` を呼ばない。
- `rollback()` を呼ぶのは `begin()` の後のエラーだけ。`begin()` の前のエラーでは呼ばない。
- 永続化は `save_project` / `save_trial` ヘルパー経由にし、リポジトリの `save()` を直接呼ばない。ヘルパーは、リポジトリの生存範囲を閉じてから `rollback()` を呼ぶ。リポジトリが生きたまま `rollback()` すると、`Arc::try_unwrap` が失敗して ROLLBACK が発行されない。この失敗はコンパイルエラーにならない。
- `RepositoryError` からの変換では、`Conflict` を別のエラーに畳み込むときに `entity` と `field` をログに残すか、`field` で分岐する。黙って捨てない。
- 外部キー違反（`NotFound`）は、参照先が決まるなら `ProjectNotFound` のような具体的な種類にする。決まらなければ `ReferenceNotFound { entity }` にする。

## scope

- 既存の Trial を返す write ユースケースは、戻り値に必要な階層を `return_scope` として受け取る。find は `read_scope_for_write(write_scope, return_scope)` で行い、save は `write_scope` で行う。新しく作った実体だけを返すユースケースは不要。詳細は `repository.md` の「集約スコープ」。
