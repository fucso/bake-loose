# AGENTS.md
## プロジェクト概要と設計思想

### 1. プロジェクト概要：bake-loose (ベイク・ルース)

このプロジェクトはパン・ピザといった複雑な調理において技術習得のための試行錯誤の履歴を構造的に記録・分析するためのパーソナルラボノートです
材料の配分・温度・発酵時間など様々な要素が影響するため完成された単一のレシピではなくプロセスの記録が重要となる

#### アプリケーションの目的
- 料理のPDCAサイクルを回し個人の技術レベルを科学的に向上させるためのツール
- クックパッドなどの結果共有ではなくプロセス管理と内省に特化する

#### 主要機能
- 試行(Trial)の記録
  - 特定の料理(Project)に対し複数の試行(Trial)を記録
- パラメーター管理
  - 加水率・捏ね時間・発酵温度など不定形な数値を構造化して記録
- フィードバック
  - Trialごとのフィードバックを記録
  - フィードバックはTrialに対して複数記録できる
    - 複数人からの評価を記録
    - 時間経過による味の変化を記録

#### UI/UX
- モバイルファースト(PWA)
  - 調理中のストレスを最小限にするためのシンプルな入力体験を実現

---

### 2. リポジトリの構成と技術スタック

このリポジトリはバックエンドとフロントエンドのコードを格納し技術キャッチアップと堅牢性を重視したモダンなスタックを採用する

#### バックエンド
- Rust (Axum)
  - メモリ安全性と高性能の学習
  - 型安全なWeb API構築経験

#### プロトコル
- GraphQL (Async-GraphQL)
  - 階層的データ構造(Project → Trial → Feedback)の効率的な取得
  - モダンAPI設計スキル習得

#### データベース
- PostgreSQL
  - 堅牢なデータ永続化
  - 不定形な調理パラメーターを格納するためのJSONB型を積極的に活用

#### フロントエンド
- Vite + React / TypeScript
  - 高速な開発体験とシンプルな構成
  - React Router によるクライアントサイドルーティング
  - Apollo Client または urql による GraphQL 連携
  - モバイルPWAによるネイティブ体験の実現 (Workbox)
- UI/UX
  - Tailwind CSS / shadcn/ui
  - 迅速なUI構築とモダンなデザインキャッチアップ

---

### 3. アプリケーションの設計思想とアーキテクチャ

#### 中心から外へ: ドメインファーストな開発アプローチ

このプロジェクトではドメインモデルとそのアクション(振る舞い)を最重要なリソースと定義し、それを中心に据えて外側の層を実装する開発手法を採用する

開発の流れ:
1. ドメインモデルの状態とアクションを定義(純粋なビジネスロジック)
2. ドメイン層が永続化や外部システムの存在を知らない形で設計
3. ユースケース層でアクションを組み合わせた業務フローを実装
4. プレゼンテーション層・インフラ層といった外側のレイヤーを後から実装

この順序により以下を実現する:
- ビジネスロジックがドメイン層に凝集される
- 永続化の詳細(PostgreSQL, JSONB等)はインフラ層の関心事として分離
- データベースやフレームワークの変更がドメインコードに影響しない

参考: [永続化を切り離したドメインモデリング](https://zenn.dev/jtechjapan_pub/articles/fc9878ec69b6a1)

#### A. ドメイン層: モデルとアクション

まず永続化を考えずにビジネスの状態と振る舞いを定義する

- モデル(状態)
  - Project
    - 調理テーマの情報(名前・説明・目標など)
    - 関連するTrialのIDリスト
  - Trial
    - 試行回の情報(実施日・パラメーター・結果など)
    - 関連するFeedbackのIDリスト
  - Feedback
    - 評価の情報(評価者・評価日時・コメント・スコアなど)

- アクション(振る舞い)
  - Project
    - create_project: 新しいプロジェクトを作成
    - update_project: プロジェクト情報を更新
    - archive_project: プロジェクトをアーカイブ
  - Trial
    - record_trial: 新しい試行を記録
    - update_trial_parameters: パラメーターを更新
    - delete_trial: 試行を削除
  - Feedback
    - add_feedback: フィードバックを追加
    - update_feedback: フィードバックを更新
    - delete_feedback: フィードバックを削除

これらのアクションは純粋な関数として実装しバリデーションやビジネスルールのチェックを行う

#### B. ユースケース層: アクションのオーケストレーション

ドメインアクションを組み合わせて業務フローを実現する層

- 役割
  - ドメインアクションを呼び出す
  - アクションの結果に応じた制御フロー
  - リポジトリ(インフラ層)を呼び出してデータを永続化
  - トランザクション境界の管理

- 実装例
  - CreateProjectUseCase
    - Project::create_projectアクションを呼び出す
    - バリデーション成功ならProjectRepositoryで永続化
    - 失敗なら適切なエラーを返す
  - RecordTrialUseCase
    - Trial::record_trialアクションを呼び出す
    - 成功ならTrialRepositoryで永続化しProjectに紐づける
    - 必要に応じて他の集約への影響を処理

#### C. 各層の責務

| 層 | ディレクトリ | 責務 |
|----|-------------|------|
| **presentation** | `src/presentation/` | GraphQLリゾルバー。ユースケースを呼び出す薄い層 |
| **use_case** | `src/use_case/` | ビジネスフローのオーケストレーション |
| **ports** | `src/ports/` | リポジトリのトレイト定義（境界の抽象化） |
| **repository** | `src/repository/` | portsの実装。DBスキーマ・SQL・変換ロジック |
| **infrastructure** | `src/infrastructure/` | DB接続など純粋な技術機能 |
| **domain** | `src/domain/` | モデルとアクション（純粋なビジネスロジック） |

#### D. バックエンドディレクトリ構成

```
backend/src/
├── main.rs
├── lib.rs
│
├── domain.rs
├── domain/
│   ├── models.rs
│   ├── models/
│   │   ├── project.rs
│   │   └── ...
│   ├── actions.rs
│   └── actions/
│       └── ...
│
├── use_case.rs
├── use_case/
│   ├── project.rs
│   ├── project/
│   │   ├── create_project.rs
│   │   └── ...
│   └── ...
│
├── ports.rs
├── ports/
│   ├── project_repository.rs
│   └── ...
│
├── repository.rs
├── repository/
│   ├── project_repo.rs
│   └── ...
│
├── infrastructure.rs
├── infrastructure/
│   └── database.rs
│
├── presentation.rs
└── presentation/
    ├── graphql.rs
    └── graphql/
        ├── schema.rs
        └── ...
```

#### E. 呼び出しの流れ（実行時）

```mermaid
flowchart LR
    A[presentation] --> B[use_case]
    B --> C[ports]
    C --> D[repository]
    D --> E[infrastructure]
    B --> F[domain]
```

#### F. 依存の方向（コンパイル時）

```mermaid
flowchart LR
    presentation --> use_case
    use_case --> ports
    use_case --> domain
    ports --> domain
    repository --> infrastructure
    repository --> ports
```

**ポイント:**
- `domain` は何にも依存しない（最内側）
- `ports` はトレイト定義、`repository` がその実装
- `use_case` は `ports` 経由で永続化（具体実装を知らない）

#### G. データフローの例

ユーザーが新しい試行を記録する場合の流れ:
1. フロントエンド(React SPA)がGraphQL mutationを送信
2. GraphQLリゾルバーがRecordTrialUseCaseを呼び出す
3. ユースケースがTrial::record_trialアクションを実行
4. バリデーション成功後TrialRepositoryで永続化
5. 結果をGraphQL経由でフロントエンドに返す

この多層構造によりドメインロジックを中心に据えつつ各層の責務を明確に分離したアプリケーションを構築する

---

### 4. データベースマイグレーション

#### ディレクトリ構成

```
backend/migrations/
├── 20240101000000_create_projects.sql
├── 20240101000001_create_trials.sql
└── 20240101000002_create_feedbacks.sql
```

#### ファイル命名規則

`{タイムスタンプ}_{操作}_{対象}.sql` の形式を使用する。

| 操作 | 例 |
|------|-----|
| create | `create_projects.sql` |
| add | `add_column_to_projects.sql` |
| drop | `drop_unused_column.sql` |
| alter | `alter_trials_parameters.sql` |

#### マイグレーションファイル例

```sql
-- 20240101000000_create_projects.sql

CREATE TABLE projects (
    id UUID PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    description TEXT,
    goal TEXT,
    status VARCHAR(20) NOT NULL DEFAULT 'Active',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_projects_status ON projects(status);
CREATE UNIQUE INDEX idx_projects_name ON projects(name);
```

#### SQLx CLI コマンド

```bash
# マイグレーション作成
sqlx migrate add <migration_name>

# マイグレーション実行
sqlx migrate run

# マイグレーション状態確認
sqlx migrate info
```

#### マイグレーションの作成フロー

1. マイグレーション SQL を作成する
2. `docker compose exec backend bash -c "cargo test"` を実行し、命名検査（`backend/tests/migration_naming.rs`）を含むテストが pass することを確認する
3. `docker compose exec backend bash -c "sqlx migrate run"` で開発用 DB に適用する

違反したマイグレーションを開発用 DB に適用してしまった場合は、未マージのマイグレーションであれば SQL を修正し、
`docker compose exec backend bash -c "sqlx database reset -y"` で開発用 DB を作り直す。
CI（`backend-ci.yml`）の `cargo test` でも同じ検査が走るため、違反はマージ前に止まる。

#### 命名規約の静的検査

`backend/tests/migration_naming.rs` が `backend/migrations/*.sql` を `pg_query`（PostgreSQL 本体のパーサー）で
解析し、DB スキーマ命名規約（`.claude/rules/backend/repository.md`）への準拠を検査する。DB には接続しない。
違反は `ファイル名:行:列  理由（期待: 名前）` の形で一覧される。

| # | 対象 | ルール |
|---|------|------|
| R1 | `CREATE [UNIQUE] INDEX` | 名前必須。`idx_{table}_{columns}` と一致（式インデックスは `idx_{table}_` で始まること） |
| R2 | 名前を明示した主キー | `{table}_pkey` と一致 |
| R3 | 名前を明示した一意制約・外部キー | `{table}_{columns}_key` / `{table}_{columns}_fkey` と一致 |
| R4 | 期待される名前 | 63 バイト超は違反（明示された名前はパーサーが 63 バイトに切り詰めるため、テーブル名・列名から組み立てた名前で判定する） |
| R5 | 解析できない SQL と `DO` ブロック | 違反 |
| R6 | `RENAME CONSTRAINT` / `ALTER INDEX ... RENAME TO` | 変更後の名前を R2・R3 / `idx_` 接頭辞で検査 |
| R7 | `ALTER TABLE ... RENAME TO` / `RENAME COLUMN` | 禁止（制約名に古い名前が残るため） |

名前を省略した PK・一意制約・FK は PostgreSQL が規約どおりの名前を付けるため検査しない。CHECK / EXCLUDE も対象外。

#### 注意事項

- マイグレーションファイルは一度適用したら変更しない
- 変更が必要な場合は新しいマイグレーションファイルを作成する
- 本番環境に適用する前に必ずローカルでテストする

---

### 5. 開発環境とコマンド実行

#### Docker Compose による開発環境

このプロジェクトでは Docker Compose を使用して開発環境を構築している。プロジェクトルートで `docker compose up` を実行することで、以下のサービスが起動する：

- `db`: PostgreSQL データベース
- `backend`: Rust (Axum) バックエンドサーバー
- `frontend`: Vite + React フロントエンドサーバー

#### コマンド実行方法

**重要**: ビルドやテストなどのコマンドは、ホストマシンではなく Docker コンテナ内で実行すること。

```bash
# バックエンドコンテナでコマンドを実行
docker compose exec backend bash -c "<command>"

# 例: cargo build
docker compose exec backend bash -c "cargo build"

# 例: cargo test
docker compose exec backend bash -c "cargo test"

# 例: cargo check
docker compose exec backend bash -c "cargo check"

# 例: SQLx マイグレーション実行
docker compose exec backend bash -c "sqlx migrate run"
```

#### ワーキングディレクトリ

各コンテナのワーキングディレクトリは以下の通り：

| サービス | ワーキングディレクトリ | マウント元 |
|----------|----------------------|------------|
| backend  | `/app`               | `./backend` |
| frontend | `/app`               | `./frontend` |

コンテナ内では既にワーキングディレクトリが設定されているため、`cd` は不要。

---

### 6. Linter / Formatter

#### 使用ツール

| ツール | 用途 |
|--------|------|
| **Clippy** | コード品質チェック（非効率なコード、バグの可能性、非慣用的な書き方の検出） |
| **rustfmt** | コードフォーマット（インデント、改行、スペースなどの統一） |

#### コマンド

```bash
# フォーマット（自動整形）
docker compose exec backend bash -c "cargo fmt"

# フォーマットチェック（ファイル変更なし）
docker compose exec backend bash -c "cargo fmt -- --check"

# Lint（警告をエラー扱い）
docker compose exec backend bash -c "cargo clippy -- -D warnings"
```

- コードを変更した後は `cargo fmt` を実行してフォーマットを統一すること
- PR作成前やコミット前には `cargo clippy` を実行して警告がないことを確認すること
