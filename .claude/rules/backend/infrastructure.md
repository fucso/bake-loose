---
paths: backend/src/infrastructure/**/*.rs
---

# Infrastructure Layer

- `crate::` の他の層に依存しない。`cargo test`（`backend/tests/layer_dependencies.rs`）が検査する。
- 技術的な土台（DB 接続プールなど）だけを置く。エンティティを操作する SQL は repository 層に置く。
- 接続先などの設定はハードコードせず、引数や環境変数から受け取る。
