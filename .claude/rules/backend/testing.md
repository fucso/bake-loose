---
paths: backend/**/*.rs
---

# Testing

- DB を使うテストは `#[sqlx::test(migrations = "./migrations")]` を使う。テストごとに使い捨ての DB が作られる。
- GraphQL の統合テストは `execute_graphql`（`backend/tests/graphql/schema.rs`）で実行する。クエリの結果は部分一致ではなく、`assert_eq!` と `json!` で完全なレスポンスを検証する。
- 書き込みユースケースには、`save()` の失敗経路のテストを必ず用意する。`rollback()` が呼ばれた回数ではなく、成功した回数（`rollback_success_count()`）を検証する。
- テスト用のモックの `save` は、本番の scope の扱いより寛容にしない。新規挿入のときも、scope 外の階層を保存しない。
