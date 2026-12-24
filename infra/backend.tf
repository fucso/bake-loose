resource "google_service_account" "backend_runtime" {
  account_id   = "backend-runtime"
  display_name = "backend の実行用"

  depends_on = [google_project_service.apis]
}

resource "google_secret_manager_secret_iam_member" "runtime_database_url" {
  secret_id = google_secret_manager_secret.database_url.id
  role      = "roles/secretmanager.secretAccessor"
  member    = google_service_account.backend_runtime.member
}

resource "google_cloud_run_v2_service" "backend" {
  name                = "bake-loose-backend"
  location            = var.region
  ingress             = "INGRESS_TRAFFIC_ALL"
  deletion_protection = false

  scaling {
    min_instance_count = 0
    max_instance_count = 1
  }

  template {
    service_account = google_service_account.backend_runtime.email

    scaling {
      min_instance_count = 0
      max_instance_count = 1
    }

    containers {
      # 初回の作成用。実際のイメージは GitHub Actions がデプロイする
      image = "us-docker.pkg.dev/cloudrun/container/hello"

      resources {
        limits = {
          cpu    = "1"
          memory = "512Mi"
        }
        cpu_idle = true
      }

      startup_probe {
        period_seconds    = 5
        timeout_seconds   = 3
        failure_threshold = 12
        http_get {
          path = "/health"
        }
      }

      env {
        name = "DATABASE_URL"
        value_source {
          secret_key_ref {
            secret  = google_secret_manager_secret.database_url.secret_id
            version = "latest"
          }
        }
      }

      env {
        name  = "FIREBASE_PROJECT_ID"
        value = var.project_id
      }

      env {
        name  = "RUST_LOG"
        value = "info"
      }

      env {
        name  = "CORS_ALLOWED_ORIGINS"
        value = local.frontend_origin
      }
    }
  }

  # デプロイのたびに変わる値。client と client_version はデプロイに使うツールが書き込む
  lifecycle {
    ignore_changes = [
      template[0].containers[0].image,
      client,
      client_version,
    ]
  }

  depends_on = [
    google_project_service.apis,
    google_secret_manager_secret_version.database_url,
    google_secret_manager_secret_iam_member.runtime_database_url,
  ]
}

# 認証は backend が Firebase の ID トークンで行うので、呼び出しは公開する
resource "google_cloud_run_v2_service_iam_member" "public_invoker" {
  location = google_cloud_run_v2_service.backend.location
  name     = google_cloud_run_v2_service.backend.name
  role     = "roles/run.invoker"
  member   = "allUsers"
}
