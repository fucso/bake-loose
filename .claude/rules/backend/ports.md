---
paths: backend/src/ports/**/*.rs
---

# Ports Layer

- 依存は domain だけ。sqlx・axum は使わない。`cargo test`（`backend/tests/layer_dependencies.rs`）が検査する。
- トレイトは `#[async_trait]` と `Send + Sync` を付け、すべてのメソッドが `Result<_, RepositoryError>` を返す。引数と戻り値は domain の型だけにする。SQL や DB 固有の型を出さない。
- ビジネスロジックをメソッドにしない（`save_if_active` など）。

## TrialScope

- 複数階層の集約（Trial → Step → Parameter）の find は、取得する階層の深さを `TrialScope` で受け取る。scope は find 専用で、`save` には渡さない。
- scope enum は `src/ports/scope/<集約>_scope.rs` に置く（例: `TrialScope`）。presentation が参照できるのは `ports::scope` 配下だけ。
- バリアント名は到達する階層名（`Trial` / `Step` / `Parameter`）にする。意味はバリアント側のドキュメントコメントにだけ書く。
- `Default` は実装しない。find の呼び出し側が必要な階層を明示する。
- 詳細は `repository.md` の「集約スコープによる fetch 範囲の制御と、変更履歴による save」を参照。

## 所有者による絞り込み

- ユーザーのデータを取得するメソッド（`find_by_id` / `find_all*` / `exists_by_name`）は `owner_id: &UserId` を必須の引数にし、所有者のデータだけを対象にする。他のユーザーのデータには、存在しない場合と同じ結果（`None` / 空）を返す。
- Trial 以下の所有者は Project で決まるため、`TrialRepository` は projects と結合して絞り込む。
- query・mutation を足したら `backend/tests/graphql/ownership.rs` に加える（`every_operation_is_covered` が検査する）。

## ソート

- 汎用の `Sort<C>` / `SortColumn` は `ports/sort.rs` にある。
- ソート可能なフィールドは `{Model}SortColumn` として、そのリポジトリのトレイトと同じファイルに定義する。
- DB のカラム名への対応づけは repository 層が実装する。
