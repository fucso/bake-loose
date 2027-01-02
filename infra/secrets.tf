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

# write-only の値の変化は Terraform が検知しないので、変えるときは secret_data_wo_version を上げる
resource "google_secret_manager_secret_version" "database_url" {
  # Neon の API が返す URI は sslmode=require で、証明書を検証しない。backend は require を拒否する
  secret                 = google_secret_manager_secret.database_url.id
  secret_data_wo         = replace(ephemeral.neon_connection_uri.db.uri, "sslmode=require", "sslmode=verify-full")
  secret_data_wo_version = 1
}
