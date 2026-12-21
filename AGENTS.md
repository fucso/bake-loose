# AGENTS.md

bake-loose は、パン・ピザ作りの試行錯誤（Project → Trial → Step → Parameter）を構造的に記録するパーソナルラボノート。モバイルファーストの PWA。開発環境の導入とサービスの使い方は [README.md](./README.md) にある。

## 技術スタック

- backend: Rust（Axum）、GraphQL（async-graphql）、PostgreSQL（sqlx）。不定形のパラメーターは JSONB に入れる。
- frontend: Vite + React / TypeScript、React Router、urql、Tailwind CSS / shadcn/ui。

## 設計

ドメインモデルとそのアクションを中心に、外側の層を後から実装する。domain は永続化も外部システムも知らない。

| 層 | ディレクトリ（`backend/src/`） | 責務 |
|----|------|------|
| presentation | `presentation/` | GraphQL のリゾルバー。use_case を呼ぶだけの薄い層 |
| use_case | `use_case/` | Action を組み合わせた業務フロー。トランザクション境界 |
| ports | `ports/` | リポジトリのトレイト |
| repository | `repository/` | ports の実装。SQL と DB モデルへの変換 |
| infrastructure | `infrastructure/` | DB 接続などの技術的な土台 |
| domain | `domain/` | モデルと Action（純粋なビジネスロジック） |

- 各層の規約は `.claude/rules/backend/` にある。対象のファイルを触ると自動で読み込まれる。
- 層の依存は `backend/tests/layer_dependencies.rs` が `cargo test` で検査する。

## コマンド

- ビルド・テストなどは、ホストではなくコンテナ内で実行する: `docker compose exec backend bash -c "<command>"`
- コンテナの作業ディレクトリは backend が `/app`、frontend が `/app`。`cd` は不要。
- コードを変更したら `cargo fmt` を実行する。PR の前やコミットの前に `cargo clippy -- -D warnings` を実行し、警告が無いことを確認する。

## 書いてよい内容

### コードコメント

backend・frontend のコードに書いてよいコメントは次のものだけ。

- 複雑なロジックの要約（途中の値の意味、計算や順序の理由）。
- テストケース・story の説明（名前で分かるものは除く）。
- リポジトリ外への依存の挙動（PostgreSQL・crate・ライブラリ・ブラウザ API・時刻の扱いなど）。
- 規約の参照先（`.claude/rules/` などのパス）。

### ドキュメント（md）

AGENTS.md・`.claude/rules/`・README に書いてよい内容は次のものだけ。箇条書きで書く。

- プロジェクトの目的・技術スタック・層の責務の概要。
- コードを読んでも分からない規約・不変条件（例: TrialScope の save scope ≤ find scope）。
- テストや静的検査がある規約は、検査のファイルを示す 1 行。
- コードの外にある手順（開発環境の導入、コマンド、マイグレーションの適用）。
- 既知の制約と、その解消の方針。

## マイグレーション

- `backend/migrations/{タイムスタンプ}_{操作}_{対象}.sql` に置く。
- スキーマオブジェクトの名前は明示せず、PostgreSQL のデフォルト名を使う。`backend/tests/migration_naming.rs` が `cargo test` で検査する。
- 適用したマイグレーションは変更せず、新しいファイルを追加する。
- 作成の手順: SQL を書く → `cargo test` で命名検査を通す → `sqlx migrate run` で開発用 DB に適用する。
- 違反したものを適用してしまったら、`sqlx database reset -y` で作り直す。開発用 DB のデータはすべて消える。

## 結合テスト（integration/）

- `integration/` は専用の `integration/compose.yaml`（DB・backend・frontend・Playwright の runner）で動く。開発用の compose とはプロジェクトも DB も別で、ポートも公開しないため、開発サーバーと同時に動かせる。
- 実行（Docker 前提）: `integration/scripts/run.sh`。compose の起動、シナリオの実行、compose の終了までを一括で行う。引数は `playwright test` に渡る（例: `integration/scripts/run.sh -g プロジェクト一覧`）。
- プロキシ越しで CA の追加が要る環境（Claude Code on the web など）では、環境変数 `EXTRA_CA_CERT_PATH` に CA ファイルのパスを入れて `run.sh` を実行する（web では `/root/.ccr/ca-bundle.crt`）。`integration/compose.extra-ca.yaml` が自動で重なり、全コンテナが host ネットワークで動く（DB は 55432）。ビルドで `deb.debian.org` などへの通信が要るため、環境の許可ホストに加えておく。
- 出力は `integration/screenshots/<画面>/<状態>.png`。
- runner だけ別イメージなのは、ブラウザとフォントを Playwright 公式イメージで固定するため。`@playwright/test`（`integration/package.json`）と `integration/Dockerfile` の版は合わせて固定している。上げるときは両方を合わせる。
- backend のサーバー時刻は libfaketime で固定している。各シナリオは冒頭で `setServerTime(...)` を呼んで初期時刻を決め、時間経過を扱うときは同じ関数で明示的に進める。
- DB は各シナリオの前に TRUNCATE する。
- `shot(page, "<画面>/<状態>")` の名前は base と head のスクショを突き合わせる鍵。変えると別のショットとして扱われる。
- 固定されるのは backend のプロセスの時刻だけ。DB の `created_at` などの既定値（`NOW()`）は固定されないので、撮る画面に出さない。

### スクショ差分レポート

- `.github/workflows/integration.yml` が、PR（opened / synchronize）ごとに merge-base と head のスクショを同じジョブで撮り、`integration/scripts/compare.ts` でショット名ごとに「変化なし / 変化あり / 追加 / 削除」に分ける。ピクセル差分ゼロを一致とする。
- 見た目の差分ではチェックは失敗しない。失敗するのはシナリオが通らないときだけ。
- base のショットは Actions のキャッシュに保存する。キー: merge-base の SHA ＋ 撮影環境（runner image、Playwright の版、`integration/compose.yaml`・`run.sh`・`test.sh`・設定・ワークフローのハッシュ）。キーが同じなら撮影を飛ばす（ログに「撮影を飛ばした」と出る）。main への push でも撮影し、その SHA を base 用に保存する。
- 見方: Job Summary に分類ごとの件数とショット名、チェックに注釈（差分があるときだけ）が出る。差分があるときは artifact `screenshot-report`（保持 14 日）に、変化ありの `changed/<名前>/{before,after,diff}.png`、`added/`、`removed/`、一覧の `index.html` が入る。
- エージェントが差分を確認する手順:
  - 実行を探す: `gh api "repos/{owner}/{repo}/actions/workflows/integration.yml/runs?head_sha=<PR の head SHA>"`
  - artifact を探す: `gh api repos/{owner}/{repo}/actions/runs/<run id>/artifacts`（`screenshot-report` が無ければ差分なし）
  - 取得する: `gh api repos/{owner}/{repo}/actions/artifacts/<artifact id>/zip > report.zip && unzip report.zip -d report`
  - `report/changed/<名前>/` の画像を見て、意図した変化かを確かめる。
- base の撮影には、merge-base の `integration/` 一式（シナリオと `compose.yaml`）を使う。merge-base に `integration/compose.yaml` が無いときは、base を空として扱い、すべて「追加」になる。
