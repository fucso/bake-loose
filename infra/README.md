# 本番環境の構築手順

- 本番環境は Terraform（`infra/`）で管理する。Terraform は開発者の手元でだけ実行し、GitHub Actions では実行しない。
- 費用を最優先にし、各サービスの無料枠に収める。Cloud Run は 0〜1 台、Neon は無操作で自動停止する。
- 以降のコマンドは、断りがなければ `infra/` で実行する。

## 構成

| サービス | 作るもの | ファイル |
|---|---|---|
| Cloud Run（シンガポール） | backend | `backend.tf` |
| Neon（シンガポール） | project と DB | `database.tf` |
| Secret Manager | `database-url` | `secrets.tf` |
| Artifact Registry | backend のイメージ（直近 2 版だけ残す） | `artifact_registry.tf` |
| Cloudflare Workers / R2 | 画面の配信先と、画像用の非公開バケット | `frontend.tf` |
| Firebase Authentication | Google ログインと許可ドメイン | `firebase.tf` |
| 予算の通知 | 予算の 50% / 90% / 100% でメール | `budget.tf` |
| Workload Identity 連携 | GitHub Actions のデプロイ権限（鍵は作らない） | `github.tf` |

## 必要なツール

- Terraform 1.17.3（版は `versions.tf` で固定している）
- Google Cloud CLI（`gcloud`）

## 1. アカウントと支払い

- Google Cloud のアカウントを作り、支払いアカウントを作る。
  - 支払いアカウントの ID と通貨を控える。
  - 予算を作るには、支払いアカウントの「請求先アカウント管理者」か「費用管理者」が必要。
- Cloudflare のアカウントを作り、R2 を有効にする（支払い方法の登録が必要）。
  - アカウント ID を控える。
- Neon のアカウントを無料プランで作る。
  - Organization settings の Organization ID を控える。

## 2. Google Cloud の project

- project を作り、支払いアカウントを紐づける。

```bash
gcloud auth login
gcloud projects create <PROJECT_ID>
gcloud billing projects link <PROJECT_ID> --billing-account=<BILLING_ACCOUNT_ID>
```

- Terraform が使う認証（ADC）を作り、クォータの課金先を設定する。

```bash
gcloud config set project <PROJECT_ID>
gcloud services enable serviceusage.googleapis.com cloudresourcemanager.googleapis.com
gcloud auth application-default login
gcloud auth application-default set-quota-project <PROJECT_ID>
```

- [Firebase コンソール](https://console.firebase.google.com/) を一度開き、利用規約に同意する（未同意だと Firebase の追加が 403 になる）。project は作らない。

## 3. Cloudflare

- Workers & Pages で、アカウントの workers.dev サブドメインを決める。
  - 決めないと apply が失敗する。
  - 画面の URL は `https://bake-loose.<サブドメイン>.workers.dev` になる。
- state 用の R2 のバケットを作る。
  - 名前は例として `bake-loose-tfstate`。公開アクセスは有効にしない。
  - 画像用の `bake-loose-images` は Terraform が作る。state と同じバケットにしない。
- R2 の API トークンを作る。
  - 権限は「オブジェクトの読み取りと書き込み」、対象は state 用のバケットだけ。
  - Access Key ID と Secret Access Key を控える。
- Terraform 用の Cloudflare API トークンを作る。対象は自分のアカウントだけにする。
  - `Workers Scripts`: 編集
  - `Workers R2 Storage`: 編集

## 4. Neon の API キー

- Account settings の API keys で作る。

## 5. OAuth クライアント

- Google Cloud コンソールの「Google Auth Platform」で、同意画面を設定する。
  - 対象は「外部」にし、アプリを公開する（テストのままだと登録したユーザーしかログインできない）。
- 「クライアント」で、種類が「ウェブ アプリケーション」のクライアントを作る。
  - 承認済みの JavaScript 生成元: `https://bake-loose.<サブドメイン>.workers.dev` と `https://<PROJECT_ID>.firebaseapp.com`
  - 承認済みのリダイレクト URI: `https://<PROJECT_ID>.firebaseapp.com/__/auth/handler`
- クライアント ID とシークレットを控える。

## 6. 環境変数と設定ファイル

- 環境変数を設定する。値をシェルの履歴やファイルに残さないようにする。

| 環境変数 | 値 |
|---|---|
| `AWS_ACCESS_KEY_ID` | state 用 R2 トークンの Access Key ID |
| `AWS_SECRET_ACCESS_KEY` | state 用 R2 トークンの Secret Access Key |
| `CLOUDFLARE_API_TOKEN` | Terraform 用の Cloudflare API トークン |
| `NEON_API_KEY` | Neon の API キー |

- 雛形をコピーして値を書く。どちらも git は無視する。

```bash
cp backend.hcl.example backend.hcl
cp terraform.tfvars.example terraform.tfvars
```

- `budget_currency` は支払いアカウントの通貨に合わせる（既定は 1000 JPY）。

## 7. 構築

```bash
terraform init -backend-config=backend.hcl
terraform plan -out=tfplan
terraform apply tfplan
```

- 有効にしたばかりの API が反映されず失敗することがある。数分待って、plan からやり直す。
- apply の直後の backend は、仮のイメージ（Cloud Run の hello）を返す。GitHub Actions がデプロイすると置き換わる。
- 画面の Worker は、GitHub Actions がデプロイするまで中身がない。

## 8. 確認

- もう一度 `terraform plan` を実行し、差分がないことを確かめる。アプリをデプロイしたあとも同じ。
- DB と画像のバケットの削除がエラーになることを確かめる。`terraform plan -destroy` が `prevent_destroy` のエラーで止まればよい。
  - `prevent_destroy` は、resource のブロックごと消す変更は防げない。plan の `destroy` は必ず読む。
- Google Cloud の権限が main からしか使えないことを、条件で確かめる。

```bash
gcloud iam workload-identity-pools providers describe github-actions \
  --location=global --workload-identity-pool=github --format='value(attributeCondition)'
```

- 実際の拒否は、デプロイのワークフローを main 以外のブランチで手動実行し、認証が失敗することで確かめる。

## 9. GitHub に登録する値

- `terraform output` の値を、リポジトリの Settings → Secrets and variables → Actions の Variables に登録する。
- `firebase_api_key` は `terraform output -raw firebase_api_key` で表示する。

| 変数名 | output |
|---|---|
| `GCP_PROJECT_ID` | `project_id` |
| `GCP_REGION` | `region` |
| `GCP_WORKLOAD_IDENTITY_PROVIDER` | `workload_identity_provider` |
| `GCP_DEPLOYER_SERVICE_ACCOUNT` | `deployer_service_account` |
| `ARTIFACT_REGISTRY_REPOSITORY` | `artifact_registry_repository` |
| `CLOUD_RUN_SERVICE` | `backend_service_name` |
| `BACKEND_URL` | `backend_url` |
| `FRONTEND_URL` | `frontend_url` |
| `FIREBASE_API_KEY` | `firebase_api_key` |
| `FIREBASE_AUTH_DOMAIN` | `firebase_auth_domain` |
| `CLOUDFLARE_WORKER_NAME` | `worker_name` |
| `R2_IMAGES_BUCKET` | `images_bucket_name` |
| `CLOUDFLARE_ACCOUNT_ID` | （output なし。手順 1 で控えた値） |

- Secrets に `CLOUDFLARE_API_TOKEN` を登録する。Terraform 用とは別に、`Workers Scripts: 編集` だけのトークンを作る。
- DB の接続文字列は GitHub に登録しない。ワークフローが Secret Manager の `database-url` から読む。
- wrangler の設定は `workers_dev = true`、`preview_urls = false` にする（Terraform の管理する値と揃える）。

## 変更する

- コードを変更し、`terraform fmt -recursive` と `terraform validate` を実行する。
- `terraform plan -out=tfplan` の内容を読み、`destroy` と `replace` がないか確かめてから `terraform apply tfplan` を実行する。
- DB の接続文字列が変わったとき（パスワードの再発行など）は、`secrets.tf` の `secret_data_wo_version` を上げて apply する。
  - 値は write-only なので、Terraform は変化を検知しない。
- プロバイダーの版を上げるときは、`versions.tf` を変えて lock を作り直す。

```bash
terraform init -upgrade -backend=false
terraform providers lock -platform=linux_amd64 -platform=darwin_arm64 -platform=darwin_amd64 -platform=windows_amd64
```

## すべて削除する

- DB のデータは戻せない。必要なら先に `pg_dump` で取り出す。
- `database.tf` の `neon_project` と `frontend.tf` の `cloudflare_r2_bucket` から、`prevent_destroy` を消す（コミットしない）。
- 画像用のバケットを空にする。
- `terraform destroy` を実行する。
- state 用のバケットと、R2・Cloudflare の API トークン、Neon の API キーを削除する。
- `gcloud projects delete <PROJECT_ID>` で project を削除する（Firebase と OAuth クライアントも消える）。
- project を残して作り直す場合、削除した Workload Identity の pool と同じ ID は 30 日間使えない。

## 秘密の扱い

- state には OAuth クライアントのシークレットなどの秘密が平文で入る。state 用のバケットは公開しない。
- `terraform.tfvars`・`backend.hcl`・plan ファイル・state はコミットしない。
- DB の接続文字列は、ephemeral リソースと write-only の引数で渡すので、state に残らない。

## 既知の制約

- DB のバックアップはない。戻せるのは Neon の履歴の 6 時間分だけ。
- backend の `sqlx` は TLS の feature を有効にしていないため、Neon に接続できない。デプロイの前に `backend/Cargo.toml` の `sqlx` に `tls-rustls-ring-webpki` を足す。
- backend は `CORS_ALLOWED_ORIGINS` を読まず、すべての生成元を許可している。読むようにすれば、この値がそのまま使える。
- 画像用の環境変数は backend に渡していない。backend が画像を扱うようになったら `backend.tf` に足す。
