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

- `global`（`backend/src/global/`）は、サーバーのライフサイクルで持つもの（環境変数の設定、DB の接続プール、トークン検証器）を持ち、起動時に初期化する。
- テストは、接続プールとトークン検証器を `global::scope` と `testing::create_app`（cargo feature `testing`）で差し替える。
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
- 本番では、main へのマージ時に、backend を切り替える前にマイグレーションを適用する。
- 適用後は古い backend が新しいスキーマで動くので、古い backend が壊れない変更にする。
  - 列の追加は、NULL 可か既定値付きにする。
  - 削除と改名は、対象を使わなくなった版を本番に出してから、別のマイグレーションで行う。
- 切り戻しは自動化していない。

## 結合テスト（integration/）

### 考え方

- 確かめるもの: ユーザーが目的を達成する操作の流れが、frontend・backend・DB をつないだ実物で最後まで通ること。下の層では確かめられない、層をまたぐつながりを見る。
  - frontend のクエリと backend のスキーマが噛み合っている。
  - 作成・更新・完了の結果が、別の画面や一覧に反映される。
  - リロードしても記録が残る。
  - 画面遷移と URL の ID の受け渡し。
- 目的: ユーザー体験のリグレッションテストであり、PR でのユーザー体験の変化をレビュワーに見せる素材である。
- シナリオの単位はユーザーの目的（ジャーニー）にする。何もない状態から始め、画面の操作で状態を作る。画面や状態ごとにシナリオを分けない。
  - シードは、操作では作れない前提（過去の日時に完了した記録など）か、操作で作ると本筋がぼやける前提にだけ使う。
- ショットは、ジャーニーの途中で画面が意味のある変化をした節目で撮る。
- 応答は差し替えない。エラーは backend が実際に返すものだけを扱う。
- 状態の網羅（読み込み中・通信失敗・入力エラー・キャンセル・確認ダイアログ・フォームの分岐）とコンポーネントの見た目の確認は、Storybook と vitest で行う。
- 新しい画面やフローは、既存のジャーニーに足すか、新しい目的として 1 本足す。ジャーニーの数は少なく保つ。

### 運用

- `integration/scenarios/` に、ジャーニーごとに 1 ファイルを置く。ジャーニーの区切りは `test.step` で表す。
- 実行（Docker 前提）: `integration/scripts/run.sh`。引数は `playwright test` に渡る（例: `integration/scripts/run.sh -g はじめての記録`）。開発サーバーと同時に動かせる。
- Claude Code on the web で動かすときの環境設定は [integration/README.md](./integration/README.md) を見る。
- 出力は `integration/screenshots/<画面>/<状態>.png`。
- `shot(page, "<画面>/<状態>")` の名前は base と head のスクショを突き合わせる鍵。変えると別のショットとして扱われる。
- ログインは各シナリオの `beforeEach` で `support/auth.ts` の `signIn(page)` を呼ぶ。compose の Firebase Auth エミュレーターにユーザーを作り、その資格情報を SDK の永続化先（IndexedDB）に書いて復元させる。ポップアップは使わない。
- backend の時刻は固定されている。各シナリオは冒頭で `setServerTime(...)` を呼んで初期時刻を決め、時間経過を扱うときは同じ関数で明示的に進める。
- 固定されるのは backend のプロセスの時刻だけ。DB の `created_at` などの既定値（`NOW()`）は固定されないので、撮る画面に出さない。
- `@playwright/test`（`integration/package.json`）と `integration/Dockerfile` の Playwright イメージは同じ版に固定している。上げるときは両方を合わせる。

### スクショ差分レポート

- `.github/workflows/integration.yml` が、PR（opened / synchronize）ごとに merge-base と head のスクショを同じジョブで撮り、`integration/scripts/compare.ts` でショット名ごとに「変化なし / 変化あり / 追加 / 削除」に分ける。ピクセル差分ゼロを一致とする。
- 見た目の差分ではチェックは失敗しない。失敗するのは、シナリオが通らないときと、レポートの作成・投稿ができないとき。
- base のショットは Actions のキャッシュに保存する。キー: merge-base の SHA ＋ 撮影環境（runner image、Playwright の版、`integration/compose.yaml`・`run.sh`・`test.sh`・設定・ワークフローのハッシュ）。キーが同じなら撮影を飛ばす（ログに「撮影を飛ばした」と出る）。main への push でも撮影し、その SHA を base 用に保存する。
- 見方: PR の Artifacts タブの `screenshot-report`。差分の有無にかかわらず push ごとに更新する（fork からの PR を除く）。比較コミット、作成日時、差分のあったスクショ（変化ありは before / after / diff を横に並べた 1 枚）、折りたたみの中に、シナリオごとに head の全ショットを撮影順につないだ GIF が載る。base の撮影に失敗したときは、比較せずに head の GIF だけを載せる。
  - PR artifacts は GitHub の公開プレビュー機能。タブを見るには、各自が Feature Preview で「Pull Request Artifacts」を有効にする。
  - 添付は 50 件まで（`gh pr-artifact` の上限）。GIF を優先し、超えた分の差分は名前だけを載せる。
- エージェントが差分を確認する手順: `gh api repos/{owner}/{repo}/pulls/<PR 番号>/artifacts` で `screenshot-report` の本文を取得し、`commit_oid` が PR の head と一致することを確かめてから、変化ありの画像を見て意図した変化かを判断する。
- base の撮影には、merge-base の `integration/` 一式（シナリオと `compose.yaml`）を使う。merge-base に `integration/compose.yaml` が無いときは、base を空として扱い、すべて「追加」になる。
