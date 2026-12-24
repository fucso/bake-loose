# Worker の入れ物だけを作る。中身（アセットと版）は GitHub Actions の wrangler がアップロードする
resource "cloudflare_worker" "frontend" {
  account_id = var.cloudflare_account_id
  name       = "bake-loose"

  subdomain = {
    enabled          = true
    previews_enabled = false
  }

  # wrangler deploy が設定ファイルの内容で上書きする
  lifecycle {
    ignore_changes = [observability, logpush, tags, tail_consumers, previews_base_config]
  }
}

locals {
  # url は、アカウントに workers.dev のサブドメインがないと値がない。末尾の / の有無に依らないよう、ホスト名に正規化する
  frontend_host   = trimsuffix(trimprefix(cloudflare_worker.frontend.subdomain.url, "https://"), "/")
  frontend_origin = "https://${local.frontend_host}"
}

resource "cloudflare_r2_bucket" "images" {
  account_id = var.cloudflare_account_id
  name       = "bake-loose-images"
  location   = "apac"

  lifecycle {
    prevent_destroy = true
  }
}
