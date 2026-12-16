# bake-loose

パン・ピザ作りの試行錯誤を記録・分析するパーソナルラボノート

## 概要

パン・ピザ作りの試行錯誤の履歴を構造的に記録・分析するアプリケーション。開発は Docker Compose で行う。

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

### 環境変数

| 変数名 | サービス | デフォルト値 | 説明 |
|--------|---------|-------------|------|
| `POSTGRES_USER` | db | bakeloose | DB ユーザー名 |
| `POSTGRES_PASSWORD` | db | bakeloose | DB パスワード |
| `POSTGRES_DB` | db | bakeloose | DB 名 |
| `DATABASE_URL` | backend | postgres://bakeloose:bakeloose@db:5432/bakeloose | 接続文字列 |
| `RUST_LOG` | backend | debug | ログレベル |
| `VITE_API_URL` | frontend | http://localhost:8080 | Backend API URL |

## 開発方法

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

```bash
# コンテナ内で依存関係追加
docker compose exec frontend pnpm add <package>

# 型チェック
docker compose exec frontend pnpm tsc --noEmit

# Lint
docker compose exec frontend pnpm lint
```

## データベースマイグレーション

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
