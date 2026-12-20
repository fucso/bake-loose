#!/usr/bin/env bash
# 結合シナリオを実行し、スクショを integration/screenshots/ に出力する。
# RUNS=N で N 回撮影し、screenshots/run-1 ... run-N の全スクショを比較する。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
IT="$ROOT/integration"
STATE="$IT/.run"
RUNS="${RUNS:-1}"
BACKEND_PORT=8080
FRONTEND_PORT=3000
DB_USER=bakeloose
DB_PASSWORD=bakeloose
DB_NAME=bakeloose_integration
export DATABASE_URL="postgres://$DB_USER:$DB_PASSWORD@localhost:5432/$DB_NAME"
export GRAPHQL_URL="http://localhost:$BACKEND_PORT/graphql"
export BASE_URL="http://localhost:$FRONTEND_PORT"

log() { echo "==> $*" >&2; }
die() { echo "integration: $*" >&2; exit 1; }

port_busy() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

mkdir -p "$STATE"
pids=()
postgres_started=0
cleanup() {
  for pid in "${pids[@]}"; do kill -- "-$pid" 2>/dev/null || true; done
  if [[ $postgres_started == 1 ]]; then service postgresql stop >/dev/null 2>&1 || true; fi
}
trap cleanup EXIT

for port in "$BACKEND_PORT" "$FRONTEND_PORT"; do
  ! port_busy "$port" || die "ポート $port が使用中です。起動中の開発サーバーを止めてから実行してください"
done

# PG_ADMIN_URL を渡すと、その PostgreSQL（CI のサービスコンテナなど）の管理者として DB を作り直す
if [[ -n "${PG_ADMIN_URL:-}" ]]; then
  pg_admin() { psql -q -v ON_ERROR_STOP=1 "$PG_ADMIN_URL" -c "$1"; }
else
  if ! pg_isready -q -h localhost; then
    log "PostgreSQL を起動"
    service postgresql start >/dev/null
    postgres_started=1
    for _ in $(seq 30); do pg_isready -q -h localhost && break; sleep 1; done
  fi
  pg_admin() { su postgres -c "psql -q -v ON_ERROR_STOP=1 -c \"$1\""; }
  su postgres -c "psql -qtAc \"SELECT 1 FROM pg_roles WHERE rolname='$DB_USER'\"" | grep -q 1 \
    || pg_admin "CREATE ROLE $DB_USER WITH LOGIN SUPERUSER PASSWORD '$DB_PASSWORD'"
fi

log "DB $DB_NAME を作り直してマイグレーションを適用"
pg_admin "DROP DATABASE IF EXISTS $DB_NAME WITH (FORCE)"
pg_admin "CREATE DATABASE $DB_NAME OWNER $DB_USER"
for f in "$ROOT"/backend/migrations/*.sql; do
  psql -q -v ON_ERROR_STOP=1 "$DATABASE_URL" -f "$f" >/dev/null
done

log "backend をビルド"
(cd "$ROOT/backend" && cargo build -q)
CARGO_TARGET_DIR="$(cd "$ROOT/backend" && cargo metadata --format-version 1 --no-deps | jq -r .target_directory)"

log "依存を導入"
(cd "$ROOT/frontend" && pnpm install --frozen-lockfile --silent)
(cd "$IT" && pnpm install --frozen-lockfile --silent)

log "backend と frontend を起動"
SERVER_PORT="$BACKEND_PORT" RUST_LOG=info \
  setsid "$CARGO_TARGET_DIR/debug/bake-loose" > "$STATE/backend.log" 2>&1 < /dev/null &
pids+=($!)
VITE_GRAPHQL_ENDPOINT="$GRAPHQL_URL" \
  setsid pnpm --dir "$ROOT/frontend" exec vite --port "$FRONTEND_PORT" --strictPort > "$STATE/frontend.log" 2>&1 < /dev/null &
pids+=($!)

wait_for() {
  local name="$1" logfile="$2"; shift 2
  for _ in $(seq 60); do "$@" >/dev/null 2>&1 && { log "$name 起動完了"; return; }; sleep 1; done
  tail -20 "$logfile" >&2
  die "$name が 60 秒以内に起動しませんでした（ログ: $logfile）"
}
wait_for backend "$STATE/backend.log" curl -sf "$GRAPHQL_URL" -H 'content-type: application/json' -d '{"query":"{__typename}"}'
wait_for frontend "$STATE/frontend.log" curl -sf "$BASE_URL/"

rm -rf "$IT/screenshots"
for i in $(seq "$RUNS"); do
  out="$IT/screenshots"
  [[ "$RUNS" == 1 ]] || out="$IT/screenshots/run-$i"
  log "撮影 $i/$RUNS → $out"
  (cd "$IT" && SCREENSHOT_DIR="$out" pnpm exec playwright test --trace off)
done

if [[ "$RUNS" -gt 1 ]]; then
  log "run-1 と他の回のスクショを比較"
  diffs=0
  while IFS= read -r f; do
    rel="${f#"$IT/screenshots/run-1/"}"
    for i in $(seq 2 "$RUNS"); do
      if ! cmp -s "$f" "$IT/screenshots/run-$i/$rel"; then
        echo "差分あり: $rel（run-1 と run-$i）" >&2
        diffs=$((diffs + 1))
      fi
    done
  done < <(find "$IT/screenshots/run-1" -name '*.png' | sort)
  [[ $diffs == 0 ]] || die "$diffs 件の差分があります"
  log "全スクショが $RUNS 回でバイト一致"
fi
