---
paths: backend/src/presentation/**/*.rs
---

# Presentation Layer

- リゾルバーは入力を整えて use_case を呼び、結果を GraphQL 型に包むだけにする。バリデーションやビジネスロジックを書かない。
- 依存してよいのは use_case、domain（読み取り）、`global`、許可リストにある `repository::PgUnitOfWork` と `ports::scope` 配下。`cargo test`（`backend/tests/layer_dependencies.rs`）が検査する。
- domain のモデルに GraphQL のアノテーションを付けない。`Project(pub DomainProject)` のようなラッパー型を作って公開する。
- 戻り値の GraphQL の selection set から `TrialScope` を組み立てて、use_case に渡す（read は find の scope、write は `return_scope`）。

## エラー変換

- 各層のエラーは種類だけを持ち、メッセージは持たせない。利用者向けメッセージとコードは presentation 層で付ける。
- use_case のエラー型と domain のエラー型に `UserFacingError` を実装する。リゾルバーは `e.to_user_facing().extend()` で変換する。
- domain エラーの変換は variant ごとに 1 度だけ `impl UserFacingError for {domain}_error::Error` に書く。use_case のエラーは `Domain(e) => e.to_user_facing()` に委譲し、Action ごとに言い回しを変えない。
- `match` にワイルドカード arm を置かない。variant を追加したときに、変換漏れがコンパイルエラーになるようにする。
- 内部エラーの詳細をクライアントに返さない。

| コード | 用途 |
|--------|------|
| `VALIDATION_ERROR` | 入力バリデーション |
| `NOT_FOUND` | リソースが無い |
| `DUPLICATE_ERROR` | 重複 |
| `CONFLICT` | 並行操作との競合（リトライで解消し得る） |
| `UNAUTHENTICATED` | 未ログインでログイン必須の操作を呼んだ |
| `REVIEWED_LOGIN_REQUIRED` | 共有リンクで、同じブラウザからログイン中につけたレビューがあり、未ログインでは変更できない |
| `INTERNAL_ERROR` | 内部エラー（詳細は隠す） |

## 認証

- presentation は認証情報（ID トークンと `X-Browser-Id`）を集めて `Accessor` を作るだけにする。どの操作が未ログインで呼べるかの知識を持たない。
- トークンのないリクエストは未ログインの `Accessor` になる。不正なトークンは GraphQL に入る前に 401 で拒否する。
- リゾルバーは `ctx.accessor()?` を use_case に渡す。ログインの検証は use_case が行う（`use-case.md`）。
- 未ログインで呼べる操作が意図せず増えないことは、`backend/tests/shared_trial.rs` の `guest_can_call_only_the_shared_link_operations` が検査する。未ログインで呼べる操作を足すときは、同じファイルの `PUBLIC_OPERATIONS` に加える。
