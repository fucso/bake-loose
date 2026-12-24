# compute の自動停止は、無料プランの既定（5 分）のままにする
resource "neon_project" "db" {
  name          = "bake-loose"
  org_id        = var.neon_org_id
  region_id     = "aws-ap-southeast-1"
  pg_version    = 17
  database_name = "bakeloose"
  database_user = "bakeloose"

  # 無料プランの上限
  history_retention_seconds = 21600

  lifecycle {
    prevent_destroy = true
  }
}

# ephemeral の値は state と plan に保存されない
ephemeral "neon_connection_uri" "db" {
  project_id = neon_project.db.id
  database   = neon_project.db.database_name
  role       = neon_project.db.database_user
}
