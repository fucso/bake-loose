# Budget API は、ユーザーの ADC ではクォータの課金先 project がないと呼べない
provider "google" {
  project               = var.project_id
  region                = var.region
  user_project_override = true
  billing_project       = var.project_id
}

provider "google-beta" {
  project               = var.project_id
  region                = var.region
  user_project_override = true
  billing_project       = var.project_id
}

# 認証情報は環境変数 CLOUDFLARE_API_TOKEN
provider "cloudflare" {}

# 認証情報は環境変数 NEON_API_KEY
provider "neon" {}
