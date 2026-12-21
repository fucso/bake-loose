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
- `shot(page, "<画面>/<状態>")` の名前は base と head のスクショを突き合わせる鍵。変えると別のショットとして扱われる。
- 表示に出る日時は、シードで固定値を渡したものだけを撮る。固定されるのは backend のプロセスの時刻だけで、DB の `created_at` などの既定値（`NOW()`）は固定されないので、撮る画面に出さない。
- 各シナリオは `beforeEach` で `resetDb()`（DB を TRUNCATE）を呼び、`support/seed.ts` で前提データを入れる。
- UI から完了した直後の完了日時のようにサーバー時刻が出てしまう箇所は、`shot(page, name, { mask: [...] })` で塗りつぶす。
- 読み込み中・取得失敗・送信失敗の画面は、`support/graphql.ts` の `holdOperation` / `abortOperation` / `rejectOperation` で応答を差し替えて撮る。
- 画面 × 状態の網羅は、空 / データあり / 記録中 / 完了済み / 入力エラー / 確認ダイアログ / 読み込み中 / 取得失敗 / 見つからない、の観点で確認する。
- 撮影の決定性は `playwright.config.ts`（ロケール・タイムゾーン・モーション削減・Service Worker 無効）と `support/shot.ts`（ポインター退避・フォント読み込み待ち・アニメーション無効）で担保している。
