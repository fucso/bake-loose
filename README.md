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
| RustFS | http://localhost:9000 | 画像を置く S3 互換のストレージ。起動時にバケット `bake-loose` を作る（`docker/rustfs/bootstrap/buckets.json`） |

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
| `S3_ENDPOINT` | backend | http://rustfs:9000 | backend から見たストレージの接続先 |
| `S3_PUBLIC_ENDPOINT` | backend | http://localhost:9000 | ブラウザから見たストレージの接続先。期限付き URL はこのホスト名で署名する。R2 では `S3_ENDPOINT` と同じ値 |
| `S3_BUCKET` | backend | bake-loose | 画像を置くバケット |
| `S3_ACCESS_KEY_ID` | backend | bakeloose | ストレージのアクセスキー（`RUSTFS_ACCESS_KEY` と同じ値） |
| `S3_SECRET_ACCESS_KEY` | backend | bakeloose-secret | ストレージのシークレットキー（`RUSTFS_SECRET_KEY` と同じ値） |
| `S3_REGION` | backend | （未設定時は `us-east-1`） | 署名に使うリージョン。R2 は `us-east-1` も受け付ける |
| `RUSTFS_ACCESS_KEY` | rustfs | bakeloose | RustFS の管理者のアクセスキー |
| `RUSTFS_SECRET_KEY` | rustfs | bakeloose-secret | RustFS の管理者のシークレットキー |
| `VITE_FIREBASE_PROJECT_ID` | frontend | demo-bake-loose | Firebase の project ID（`demo-` 始まりのエミュレーター専用の値） |
| `VITE_FIREBASE_AUTH_EMULATOR_HOST` | frontend | localhost:9099 | ブラウザから見た Auth エミュレーターの接続先。未設定なら実在の Firebase に接続する |
| `VITE_FIREBASE_API_KEY` | frontend | （未設定時は `demo-api-key`） | Firebase Web の API キー。エミュレーター接続時は不要 |
| `VITE_FIREBASE_AUTH_DOMAIN` | frontend | （未設定時は `<project ID>.firebaseapp.com`） | Firebase Auth のドメイン。ポップアップログインに必要。実在の project に接続するときだけ設定する |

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
