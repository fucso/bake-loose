# pr-screencast の各スクリプトが source する共通設定。単体では実行しない。
set -euo pipefail

SKILL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(git -C "$SKILL_DIR" rev-parse --show-toplevel)"
# origin の URL（プロキシ経由の URL も含む）の末尾 2 要素を owner/repo とする
REPO="$(git -C "$REPO_ROOT" remote get-url origin | sed -E 's#\.git$##; s#^.*[/:]([^/]+/[^/]+)$#\1#')"

STATE_ROOT="${PR_SCREENCAST_DIR:-/tmp/pr-screencast}"
BACKEND_PORT=8080
FRONTEND_PORT=3000
AUTH_PORT=9099
FIREBASE_PROJECT_ID=demo-bake-loose
FIREBASE_TOOLS_VERSION=14
AUTH_EMULATOR_HOST="localhost:$AUTH_PORT"
DB_USER=bakeloose
DB_PASSWORD=bakeloose
DB_NAME=bakeloose_screencast
DATABASE_URL="postgres://$DB_USER:$DB_PASSWORD@localhost:5432/$DB_NAME"
ASSETS_BRANCH=assets

die() { echo "pr-screencast: $*" >&2; exit 1; }
log() { echo "==> $*" >&2; }

# PR 番号を検証し、PR ごとの作業ディレクトリ変数を設定する
init_state() {
  [[ "${1:-}" =~ ^[0-9]+$ ]] || die "PR 番号を指定してください（例: $(basename "$0") 86）"
  PR="$1"
  STATE="$STATE_ROOT/pr-$PR"
  APP="$STATE/app"
  RUNNER="$STATE/runner"
  mkdir -p "$STATE"
}

head_sha() { jq -r .head.sha "$STATE/pr.json"; }

# 直近の record.sh の出力ディレクトリ
latest_out() {
  [[ -f "$STATE/latest" ]] || die "撮影結果がありません。先に record.sh を実行してください"
  cat "$STATE/latest"
}
