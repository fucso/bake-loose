output "project_id" {
  value = var.project_id
}

output "region" {
  value = var.region
}

output "backend_service_name" {
  value = google_cloud_run_v2_service.backend.name
}

output "backend_url" {
  value = google_cloud_run_v2_service.backend.uri
}

output "frontend_url" {
  value = local.frontend_origin
}

output "artifact_registry_repository" {
  value = "${var.region}-docker.pkg.dev/${var.project_id}/${google_artifact_registry_repository.backend.repository_id}"
}

output "workload_identity_provider" {
  value = google_iam_workload_identity_pool_provider.github_actions.name
}

output "deployer_service_account" {
  value = google_service_account.github_deployer.email
}

# ブラウザに配る公開の値。sensitive は plan と apply の表示に出さないため
output "firebase_api_key" {
  value     = data.google_firebase_web_app_config.frontend.api_key
  sensitive = true
}

output "firebase_auth_domain" {
  value = data.google_firebase_web_app_config.frontend.auth_domain
}

output "worker_name" {
  value = cloudflare_worker.frontend.name
}

output "images_bucket_name" {
  value = cloudflare_r2_bucket.images.name
}
