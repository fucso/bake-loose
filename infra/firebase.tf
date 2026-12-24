resource "google_firebase_project" "this" {
  provider = google-beta
  project  = var.project_id

  depends_on = [google_project_service.apis]
}

resource "google_firebase_web_app" "frontend" {
  provider     = google-beta
  project      = google_firebase_project.this.project
  display_name = "bake-loose"
}

data "google_firebase_web_app_config" "frontend" {
  provider   = google-beta
  project    = google_firebase_project.this.project
  web_app_id = google_firebase_web_app.frontend.app_id
}

resource "google_identity_platform_config" "this" {
  project = var.project_id

  authorized_domains = [
    "${var.project_id}.firebaseapp.com",
    trimprefix(local.frontend_origin, "https://"),
  ]

  depends_on = [google_firebase_project.this]
}

resource "google_identity_platform_default_supported_idp_config" "google" {
  idp_id        = "google.com"
  client_id     = var.google_oauth_client_id
  client_secret = var.google_oauth_client_secret
  enabled       = true

  depends_on = [google_identity_platform_config.this]
}
