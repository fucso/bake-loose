mock_provider "google" {
  mock_resource "google_service_account" {
    defaults = { member = "serviceAccount:x@p.iam.gserviceaccount.com", email = "x@p.iam.gserviceaccount.com", name = "projects/p/serviceAccounts/x@p.iam.gserviceaccount.com" }
  }
  mock_data "google_project" {
    defaults = { number = "123" }
  }
}
mock_provider "google-beta" {}
mock_provider "neon" {}
mock_provider "cloudflare" {
  mock_resource "cloudflare_worker" {
    defaults = { subdomain = { url = "https://bake-loose.example.workers.dev/" } }
  }
}
variables {
  project_id                 = "p"
  billing_account_id         = "b"
  alert_email                = "a@example.com"
  cloudflare_account_id      = "c"
  neon_org_id                = "o"
  google_oauth_client_id     = "i"
  google_oauth_client_secret = "s"
}
run "apply" {
  assert {
    condition     = local.frontend_origin == "https://bake-loose.example.workers.dev"
    error_message = local.frontend_origin
  }
  assert {
    condition     = google_iam_workload_identity_pool_provider.github_actions.attribute_condition == "assertion.repository_id == '1113864471' && assertion.ref == 'refs/heads/main' && assertion.event_name in ['push', 'workflow_dispatch']"
    error_message = google_iam_workload_identity_pool_provider.github_actions.attribute_condition
  }
  assert {
    condition     = google_cloud_run_v2_service.backend.template[0].scaling[0].max_instance_count == 1
    error_message = "max"
  }
}
