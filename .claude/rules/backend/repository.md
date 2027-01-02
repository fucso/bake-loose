---
paths: backend/src/repository/**/*.rs
---

# Repository Layer

- ports のトレイトを実装し、SQL とドメインモデル ↔ DB モデル（`*Row`）の変換だけを担う。ビジネスロジック・バリデーション・トランザクション境界（`begin`）を持たない。
- 画像の実体は `PgImageRepository` が infrastructure のオブジェクトストレージに置く。キー・URL の有効期限・Content-Type もここで決める。実体の操作（`*_content`）はトランザクションに含まれない。
- ドメインモデルを `FromRow` にしない。復元は `Row` から `from_raw()` で行う（`from_raw` を呼んでよいのは repository 層だけ）。
- SQL はプレースホルダ（`$1`）で値を渡し、`format!` で値を埋め込まない。ORDER BY の列名は `SortColumn::as_sql_column()` 経由にする。
- sqlx のエラーは `map_sqlx_error` で `RepositoryError` に変換する。`Internal` に畳まない。
- Pool と Transaction の分岐は `PgExecutor` の中に閉じる。リポジトリに分岐を書かない。新しいクエリの形が要るなら `PgExecutor` にメソッドを足す。
- 保存は UPSERT（`ON CONFLICT`）にして冪等にする。
- マイグレーションの命名規約は `backend/tests/migration_naming.rs` が検査する。

## スキーマ命名規約と `map_sqlx_error`

- テーブルは複数形の snake_case、Rust のエンティティ名はその単数形にする。外部キーのカラムは `{参照先の単数形}_id`。
- 既存テーブル名の複数形で始まるテーブル名（`steps` があるときの `steps_archive`）は作らない。制約名の接頭辞から外部キーの向きを判定するため。
- `map_sqlx_error` は、PostgreSQL のデフォルトの制約名から entity と field を復元する（`naming_conventions.rs`）。規約から外れた名前はコンパイルが通るので、エラーの分類だけが静かに崩れる。制約名やテーブル名を変えるときは、`naming_conventions.rs` とそのテストも直す。

## 集約スコープによる fetch 範囲の制御と、変更履歴による save

複数階層の集約（Trial → Step → Parameter）の find は、`TrialScope` が指す深さまでしか処理しない。save は scope を受け取らず、集約が記録した変更履歴（`Trial::changes()`）だけを反映する。

- find: scope が満たさない階層に SELECT を発行しない。scope の分岐は階層を扱うかどうかを決める呼び出し側に置く（`if scope < TrialScope::Step { … }`）。階層ごとのヘルパーにスコープ外のバリアントの処理を持たせない。
- save: 変更履歴を記録順に処理し、変更ごとに必要な INSERT / UPDATE / DELETE だけを発行する。履歴が空なら何も書き込まない。
  - 追加は `INSERT`（ID 重複は `map_sqlx_error` に従う）。Step の追加は、その時点の Parameter も一緒に書く。
  - 更新・削除の対象が 0 行（別リクエストが先に削除したなど）なら `RepositoryError::NotFound` を返し、黙って成功させない。Step の削除では `ON DELETE CASCADE` で Parameter も消える。
  - 集約に含まれないレコードを消す差分削除（`DELETE ... WHERE NOT (id = ANY(...))`）や、集約全体の UPSERT による洗い替えを書かない。DB から消えるのは、ドメインが明示的に削除したものだけにする。
  - 部分スコープで取得した集約を save しても、取得していない階層は履歴に現れないので消えない。`return_scope` のために読んだ下位階層も書き戻されない。

**write ユースケースの `return_scope`**

- write ユースケースは find した集約を加工して返す。書き込みに必要な階層だけで find すると、戻り値から下位の階層が黙って消える（`updateTrial { steps { id } }` が常に `steps: []` を返すなど）。そのため、戻り値に必要な階層を `return_scope` で受け取り、find を `read_scope_for_write(write_scope, return_scope)`（深い方）で広げる。
- 新規に作った実体だけを返すユースケース（`create_trial`, `add_step`）は、下位の階層が作成直後で空なので `return_scope` は不要。既存の集約を返すユースケースを、これらを前例にして `return_scope` なしで追加しない。

**保証しない範囲**

- 同じフィールドへの後勝ちの上書き（lost update）は防げない。別リクエストが追加した Step は消えないが、行ロックも version もない。解消するには、`SELECT … FOR UPDATE` で Trial 行をロックするか、楽観ロックを入れる。
