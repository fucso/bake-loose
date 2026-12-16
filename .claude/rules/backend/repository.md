---
paths: backend/src/repository/**/*.rs
---

# Repository Layer

- ports のトレイトを実装し、SQL とドメインモデル ↔ DB モデル（`*Row`）の変換だけを担う。ビジネスロジック・バリデーション・トランザクション境界（`begin`）を持たない。
- ドメインモデルを `FromRow` にしない。復元は `Row` から `from_raw()` で行う（`from_raw` を呼んでよいのは repository 層だけ。検査あり）。
- SQL はプレースホルダ（`$1`）で値を渡し、`format!` で値を埋め込まない。ORDER BY の列名は `SortColumn::as_sql_column()` 経由にする。
- sqlx のエラーは `map_sqlx_error` で `RepositoryError` に変換する。`Internal` に畳まない。
- Pool と Transaction の分岐は `PgExecutor` の中に閉じる。リポジトリに分岐を書かない。新しいクエリの形が要るなら `PgExecutor` にメソッドを足す。
- 保存は UPSERT（`ON CONFLICT`）にして冪等にする。
- マイグレーションの命名規約は `backend/tests/migration_naming.rs` が検査する。

## スキーマ命名規約と `map_sqlx_error`

- テーブルは複数形の snake_case、Rust のエンティティ名はその単数形にする。外部キーのカラムは `{参照先の単数形}_id`。
- 既存テーブル名の複数形で始まるテーブル名（`steps` があるときの `steps_archive`）は作らない。制約名の接頭辞から外部キーの向きを判定するため。
- `map_sqlx_error` は、PostgreSQL のデフォルトの制約名から entity と field を復元する（`naming_conventions.rs`）。規約から外れた名前はコンパイルが通るので、エラーの分類だけが静かに崩れる。制約名やテーブル名を変えるときは、`naming_conventions.rs` とそのテストも直す。

## 集約スコープ

複数階層の集約（Trial → Step → Parameter）の find / save は、`TrialScope` が指す深さまでしか処理しない。

- scope が満たさない階層には、find で SELECT を、save で DELETE / INSERT / UPDATE を発行しない。save は渡されたスナップショットで DB を洗い替えるので、浅い scope で読んだ集約を save しても下位の階層が消えない。この性質が崩れるので、scope の判定より前に無条件の DELETE / UPSERT を書かない。
- scope の分岐は階層を扱うかどうかを決める呼び出し側に置く（`if scope < TrialScope::Step { … }`）。階層ごとのヘルパーにスコープ外のバリアントの処理を持たせない。
- `TrialScope` の `Default` は実装しない。呼び出し側が明示する。

**不変条件: save scope ≤ find scope**

- find した scope より深い scope で save すると、読んでいない階層が「削除された」と解釈され、DB の実データが消える。型でも実行時でも強制されていない。
- 今は、find に `read_scope_for_write(write_scope, return_scope)`（`write_scope` 以上）を、save に `write_scope` を使うことで守っている。scope の組み立てを変えるときは、この関係を崩さない。

**write ユースケースの `return_scope`**

- write ユースケースは find した集約を加工して返す。書き込みに必要な階層だけで find すると、戻り値から下位の階層が黙って消える（`updateTrial { steps { id } }` が常に `steps: []` を返すなど）。そのため、戻り値に必要な階層を `return_scope` で受け取り、find を `read_scope_for_write` で広げる。save は `write_scope` のままにする。
- 新規に作った実体だけを返すユースケース（`create_trial`, `add_step`）は、下位の階層が作成直後で空なので `return_scope` は不要。既存の集約を返すユースケースを、これらを前例にして `return_scope` なしで追加しない。

**保証しない範囲**

- find と save の間に、別リクエストが commit した変更は防げない（find はトランザクションの外、行ロックも version もない）。たとえば、別リクエストが追加した Step が、洗い替えで消える。解消するには、find をトランザクション内に移して `SELECT … FOR UPDATE` で Trial 行をロックするか、楽観ロックを入れる。
