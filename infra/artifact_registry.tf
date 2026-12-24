resource "google_artifact_registry_repository" "backend" {
  location      = var.region
  repository_id = "bake-loose"
  format        = "DOCKER"

  cleanup_policy_dry_run = false

  # 両方の条件に当たる版は KEEP が優先される
  cleanup_policies {
    id     = "keep-recent"
    action = "KEEP"
    most_recent_versions {
      keep_count = 2
    }
  }

  cleanup_policies {
    id     = "delete-old"
    action = "DELETE"
    condition {
      tag_state = "ANY"
    }
  }

  depends_on = [google_project_service.apis]
}
