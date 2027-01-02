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
| Firebase Auth Emulator | http://localhost:9099 | Firebase Authentication のエミュレーター（Google ログインを外部ネットワークなしで模擬） |

### 環境変数

| 変数名 | サービス | デフォルト値 | 説明 |
|--------|---------|-------------|------|
| `POSTGRES_USER` | db | bakeloose | DB ユーザー名 |
| `POSTGRES_PASSWORD` | db | bakeloose | DB パスワード |
| `POSTGRES_DB` | db | bakeloose | DB 名 |
| `DATABASE_URL` | backend | postgres://bakeloose:bakeloose@db:5432/bakeloose | 接続文字列 |
| `RUST_LOG` | backend | debug | ログレベル |
| `SERVER_PORT` | backend | 8080 | 待ち受けるポート番号 |
| `CORS_ALLOWED_ORIGINS` | backend | http://localhost:3000 | CORS で許可するオリジン（カンマ区切り、末尾の `/` なし）。未設定ならどのオリジンも許可しない |
| `GRAPHIQL_ENABLED` | backend | true | `true` のときだけ `GET /graphql` で GraphiQL を開ける。未設定なら無効 |
| `VITE_API_URL` | frontend | http://localhost:8080 | Backend API URL |
| `FIREBASE_PROJECT_ID` | backend | demo-bake-loose | Firebase の project ID（`demo-` 始まりのエミュレーター専用の値） |
| `FIREBASE_AUTH_EMULATOR_HOST` | backend | firebase-emulator:9099 | コンテナ内から見た Auth エミュレーターの接続先 |
| `VITE_FIREBASE_PROJECT_ID` | frontend | demo-bake-loose | Firebase の project ID（`demo-` 始まりのエミュレーター専用の値） |
| `VITE_FIREBASE_AUTH_EMULATOR_HOST` | frontend | localhost:9099 | ブラウザから見た Auth エミュレーターの接続先。未設定なら実在の Firebase に接続する |
| `VITE_FIREBASE_API_KEY` | frontend | （未設定時は `demo-api-key`） | Firebase Web の API キー。エミュレーター接続時は不要 |
| `VITE_FIREBASE_AUTH_DOMAIN` | frontend | （未設定時は `<project ID>.firebaseapp.com`） | Firebase Auth のドメイン。ポップアップログインに必要。実在の project に接続するときだけ設定する |

- TLS が必須の DB には、`DATABASE_URL` のクエリで `sslmode=verify-full` を指定する（例: `postgres://user:pass@host/db?sslmode=verify-full`）。同梱の webpki のルート証明書で、証明書とホスト名を検証する。`require` は証明書を検証しないため、指定すると起動に失敗する。

## 本番環境

- 本番環境の構築・変更・削除の手順は [infra/README.md](./infra/README.md) を見る。
- main へのマージは、本番に自動でデプロイされる（[infra/README.md の「デプロイ」](./infra/README.md#デプロイ)）。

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

```bash
# マイグレーション作成
docker compose exec backend sqlx migrate add <migration_name>

# マイグレーション実行
docker compose exec backend sqlx migrate run

# マイグレーション状態確認
docker compose exec backend sqlx migrate info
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
