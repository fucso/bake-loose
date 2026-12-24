# Secret Manager の無料枠は、有効な版が 6 個まで
resource "google_secret_manager_secret" "database_url" {
  secret_id = "database-url"

  replication {
    user_managed {
      replicas {
        location = var.region
      }
    }
  }

  depends_on = [google_project_service.apis]
}

# 接続文字列は write-only の引数で渡し、state に残さない。
# write-only の値の変化は Terraform が検知しないので、変えるときは secret_data_wo_version を上げる
resource "google_secret_manager_secret_version" "database_url" {
  secret                 = google_secret_manager_secret.database_url.id
  secret_data_wo         = ephemeral.neon_connection_uri.db.uri
  secret_data_wo_version = 1
}
