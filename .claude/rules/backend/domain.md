---
paths: backend/src/domain/**/*.rs
---

# Domain Layer

- 依存は std・serde・uuid・`crate::domain` だけ。chrono は `timezone.rs` だけで使う。`cargo test`（`backend/tests/layer_dependencies.rs`）が検査する。
- 日時は `timezone.rs` の `JstDateTime` で扱う。
- ID は NewType（`ProjectId(pub Uuid)` など）。
- モデルのミューテーションメソッドにバリデーションを入れない。バリデーションは Action の `validate` で行う。
- `from_raw()` は repository 層の復元専用。Action・use_case から呼ばない。
- 子エンティティ（`Trial` の `Step` / `Parameter`）への変更は `Trial::update_step` を通す。Step の書き換えメソッドは `StepChange`（`#[must_use]`、`step.rs` の外では作れない）を返し、`update_step` が変更履歴（`Trial::changes()`）に記録する。Trial に Step / Parameter ごとの操作メソッドを足さない。リポジトリは履歴の変更だけを反映するので、記録されない変更は保存されない。
- 1 回の `update_step` で記録できる変更は 1 つ。複数の操作は `update_step` を複数回呼ぶ。変更を返さない `Step::with_parameter` は、集約に追加する前の新規 Step の組み立てにだけ使う。
- 親子のある集約は親→子→孫の順に構築する。子は親の ID を引数に取る。
- 1 つの Action が操作するのは、独立したライフサイクルを持たない範囲までにする。複数の集約にまたがる流れは use_case が Action を順に呼んで組み立てる。use_case は Action の `Command` を再定義せずそのまま使う。

## エラー

- エラーはドメイン単位で `domain/errors/{domain}_error.rs` に 1 つの enum として持つ。メッセージは含めず、種類だけにする。
- Validator は `Result<(), domain error>` を返す。モデルの実体は返さない。
- Action は `pub use crate::domain::errors::{domain}_error::Error;` で再エクスポートし、Validator の結果を `?` でそのまま伝播させる。Action ごとの Error 型や `impl From` は作らない。
- 利用者向けメッセージへの変換は presentation 層で variant ごとに 1 度だけ行う（`presentation.md`）。

## テスト

- Validator は条件ごとに境界値まで網羅する。Action は Validator が適用されることと、Action 固有の分岐だけを確かめる。
