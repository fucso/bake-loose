variable "project_id" {
  type        = string
  description = "Google Cloud の project ID"
}

variable "billing_account_id" {
  type        = string
  description = "支払いアカウントの ID"
}

variable "alert_email" {
  type        = string
  description = "予算の通知先のメールアドレス"
}

variable "cloudflare_account_id" {
  type        = string
  description = "Cloudflare のアカウント ID"
}

variable "neon_org_id" {
  type        = string
  description = "Neon の Organization ID"
}

variable "google_oauth_client_id" {
  type        = string
  description = "Google ログインに使う OAuth クライアントの ID"
}

variable "google_oauth_client_secret" {
  type        = string
  description = "Google ログインに使う OAuth クライアントのシークレット"
  sensitive   = true
}

variable "budget_amount" {
  type        = number
  description = "月の予算額（budget_currency の単位。整数）"
  default     = 1000

  validation {
    condition     = var.budget_amount > 0 && floor(var.budget_amount) == var.budget_amount
    error_message = "budget_amount は 1 以上の整数にする。"
  }
}

variable "budget_currency" {
  type        = string
  description = "予算の通貨。支払いアカウントの通貨と同じにする"
  default     = "JPY"
}

variable "region" {
  type        = string
  description = "Google Cloud のリージョン"
  default     = "asia-southeast1"
}

variable "github_repository" {
  type        = string
  description = "デプロイする GitHub のリポジトリ（owner/name）"
  default     = "fucso/bake-loose"
}

variable "github_repository_id" {
  type        = string
  description = "デプロイを許可する GitHub のリポジトリの数値 ID"
  default     = "1113864471"
}
