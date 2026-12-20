# bake-loose

パン・ピザ作りの試行錯誤を記録・分析するパーソナルラボノート

## システム概要

bake-loose は、パン・ピザといった複雑な調理における技術習得のための試行錯誤の履歴を構造的に記録・分析するアプリケーションです。

### 目的

- 料理の PDCA サイクルを回し、個人の技術レベルを科学的に向上させる
- クックパッドなどの結果共有ではなく、プロセス管理と内省に特化

### 主要機能

| 機能 | 説明 |
|------|------|
| **Project** | 調理テーマ（例: カンパーニュ、ナポリピッツァ）を管理 |
| **Trial** | 各プロジェクトに対する試行を記録（加水率、発酵温度、捏ね時間など） |
| **Feedback** | 試行ごとの評価を記録（複数人・時間経過による変化も対応） |

### 技術スタック

| レイヤー | 技術 |
|---------|------|
| Frontend | Vite + React / TypeScript |
| Backend | Rust (Axum) + GraphQL (Async-GraphQL) |
| Database | PostgreSQL |
| Auth (開発用) | Firebase Authentication Emulator |
| Infrastructure | Docker Compose |

## 環境構築手順

### 前提条件

- Docker Desktop がインストールされていること
- Docker Compose が利用可能であること

### 起動手順

```bash
# リポジトリをクローン
git clone <repository-url>
cd bake-loose

# コンテナをビルド・起動
docker compose up --build
```

### サービス一覧

| サービス | URL | 説明 |
|---------|-----|------|
| Frontend | http://localhost:3000 | React SPA |
| Backend | http://localhost:8080 | Axum API サーバー |
| Database | localhost:5432 | PostgreSQL |
| Firebase Auth Emulator | http://localhost:9099 | Firebase Authentication のエミュレーター（Google ログインを外部ネットワークなしで模擬） |

### 環境変数

| 変数名 | サービス | デフォルト値 | 説明 |
|--------|---------|-------------|------|
| `POSTGRES_USER` | db | bakeloose | DB ユーザー名 |
| `POSTGRES_PASSWORD` | db | bakeloose | DB パスワード |
| `POSTGRES_DB` | db | bakeloose | DB 名 |
| `DATABASE_URL` | backend | postgres://bakeloose:bakeloose@db:5432/bakeloose | 接続文字列 |
| `RUST_LOG` | backend | debug | ログレベル |
| `VITE_API_URL` | frontend | http://localhost:8080 | Backend API URL |
| `FIREBASE_PROJECT_ID` | backend | demo-bake-loose | Firebase の project ID（`demo-` 始まりのエミュレーター専用の値） |
| `FIREBASE_AUTH_EMULATOR_HOST` | backend | firebase-emulator:9099 | コンテナ内から見た Auth エミュレーターの接続先 |
| `VITE_FIREBASE_API_KEY` | frontend | demo-api-key | Firebase の Web API キー（エミュレーターでは任意の非空文字列でよい） |
| `VITE_FIREBASE_AUTH_DOMAIN` | frontend | （未設定） | Firebase の authDomain。エミュレーターに接続しない環境では必須 |
| `VITE_FIREBASE_APP_ID` | frontend | （未設定） | Firebase の App ID。任意 |
| `VITE_FIREBASE_PROJECT_ID` | frontend | demo-bake-loose | Firebase の project ID（`demo-` 始まりのエミュレーター専用の値） |
| `VITE_FIREBASE_AUTH_EMULATOR_HOST` | frontend | localhost:9099 | ブラウザから見た Auth エミュレーターの接続先。設定するとエミュレーターに接続し、未設定なら実際の Firebase に接続する |

## 開発方法

### ディレクトリ構成

```
bake-loose/
├── compose.yaml
├── backend/
│   ├── Dockerfile
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── domain/           # モデル・アクション（純粋）
│       ├── use_case/         # ビジネスフロー
│       ├── ports/            # リポジトリトレイト
│       ├── repository/       # ports実装（SQL・スキーマ）
│       ├── infrastructure/   # DB接続
│       └── presentation/     # GraphQL
└── frontend/
    ├── Dockerfile
    ├── package.json
    └── src/
        └── ...
```

### 開発サーバーの起動

```bash
docker compose up
```

- **Backend**: `cargo-watch` によるホットリロード（ソース変更時に自動再コンパイル）
- **Frontend**: Vite HMR によるホットリロード

### コンテナへのアクセス

```bash
# Backend コンテナに入る
docker compose exec backend bash

# Frontend コンテナに入る
docker compose exec frontend sh

# PostgreSQL に接続
docker compose exec db psql -U bakeloose -d bakeloose
```

### ログの確認

```bash
# 全サービスのログ
docker compose logs -f

# 特定サービスのログ
docker compose logs -f backend
docker compose logs -f frontend
```

### コンテナの停止・削除

```bash
# 停止（コンテナを保持、再開が速い）
docker compose stop

# 再開
docker compose start

# 停止してコンテナを削除（クリーンアップ）
docker compose down

# ボリュームも含めて削除（DB データもリセット）
docker compose down -v
```

### Backend 開発

Backend は Rust + Axum で構築されています。

```bash
# コンテナ内でビルド確認
docker compose exec backend cargo build

# テスト実行
docker compose exec backend cargo test
```

#### Linter / Formatter

| ツール | 用途 | コマンド |
|--------|------|----------|
| **Clippy** | コード品質チェック（非効率なコード、バグの可能性、非慣用的な書き方の検出） | `cargo clippy` |
| **rustfmt** | コードフォーマット（インデント、改行、スペースなどの統一） | `cargo fmt` |

```bash
# フォーマット（自動整形）
docker compose exec backend cargo fmt

# フォーマットチェック（CI向け、ファイル変更なし）
docker compose exec backend cargo fmt -- --check

# Lint
docker compose exec backend cargo clippy

# Lint（警告をエラー扱い、CI向け）
docker compose exec backend cargo clippy -- -D warnings
```

### Frontend 開発

Frontend は Vite + React + TypeScript で構築されています。

```bash
# コンテナ内で依存関係追加
docker compose exec frontend pnpm add <package>

# 型チェック
docker compose exec frontend pnpm tsc --noEmit

# Lint
docker compose exec frontend pnpm lint
```

## アーキテクチャ

ドメインモデルを中心に据え、外側のレイヤーに依存しない設計を採用。

### レイヤー構成

| 層 | 責務 |
|----|------|
| **presentation** | GraphQLリゾルバー |
| **use_case** | ビジネスフローのオーケストレーション |
| **ports** | リポジトリトレイト（境界の抽象化） |
| **repository** | portsの実装（SQL・スキーマ） |
| **infrastructure** | DB接続など純粋な技術機能 |
| **domain** | モデルとアクション（純粋なビジネスロジック） |

### 呼び出しの流れ（実行時）

```mermaid
flowchart LR
    presentation --> use_case --> ports --> repository --> infrastructure
    use_case --> domain
```

### 依存の方向（コンパイル時）

```mermaid
flowchart LR
    presentation --> use_case
    use_case --> ports
    use_case --> domain
    ports --> domain
    repository --> infrastructure
    repository --> ports
```

詳細は [AGENTS.md](./AGENTS.md) を参照。

## データベースマイグレーション

### ディレクトリ構成

```
backend/migrations/
├── 20240101000000_create_projects.sql
├── 20240101000001_create_trials.sql
└── 20240101000002_create_feedbacks.sql
```

### SQLx CLI コマンド

```bash
# マイグレーション作成
sqlx migrate add <migration_name>

# マイグレーション実行
sqlx migrate run

# マイグレーション状態確認
sqlx migrate info
```

### Docker 環境での実行

```bash
# コンテナ内でマイグレーション実行
docker compose exec backend sqlx migrate run
```

## テスト

### テスト用データベース

テストは `sqlx::test` マクロを使用しており、テストごとに一時的なデータベースが自動作成・削除されます。開発用DBのデータに影響を与えることはありません。

### テストの実行

```bash
# 全テスト実行
docker compose exec backend cargo test

# 特定のテストを実行
docker compose exec backend cargo test repository::project_repo::tests
```
