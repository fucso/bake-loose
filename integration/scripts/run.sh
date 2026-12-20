#!/usr/bin/env bash
# 結合シナリオを実行し、スクショを integration/screenshots/ に出力する。
# RUNS=N で N 回撮影し、screenshots/run-1 ... run-N の全スクショを比較する。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
IT="$ROOT/integration"
RUNS="${RUNS:-1}"
DB_NAME=bakeloose_integration

cd "$ROOT"
compose() { docker compose --profile integration "$@"; }

log() { echo "==> $*" >&2; }
die() { echo "integration: $*" >&2; exit 1; }

cleanup() { compose rm -sf integration integration-frontend integration-backend >/dev/null 2>&1 || true; }
trap cleanup EXIT

log "DB $DB_NAME を作り直す"
docker compose up -d --wait db
docker compose exec -T db psql -q -U bakeloose -d postgres -c "DROP DATABASE IF EXISTS $DB_NAME WITH (FORCE)"
docker compose exec -T db psql -q -U bakeloose -d postgres -c "CREATE DATABASE $DB_NAME OWNER bakeloose"

log "backend と frontend を起動（マイグレーションは backend の起動時に適用）"
compose up -d --build --wait integration-backend integration-frontend

rm -rf "$IT/screenshots"
for i in $(seq "$RUNS"); do
  out=screenshots
  [[ "$RUNS" == 1 ]] || out="screenshots/run-$i"
  log "撮影 $i/$RUNS → integration/$out"
  compose run --rm --build -e SCREENSHOT_DIR="$out" integration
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
