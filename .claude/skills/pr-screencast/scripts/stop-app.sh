#!/usr/bin/env bash
# start-app.sh で起動したプロセスと worktree を片付ける。撮影結果（$STATE/out）は残す。
# 使い方: stop-app.sh <pr-number>
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"

for name in backend frontend auth-emulator; do
  pidfile="$STATE/$name.pid"
  [[ -f "$pidfile" ]] || continue
  kill -- "-$(cat "$pidfile")" 2>/dev/null || true
  rm -f "$pidfile"
done
if [[ -f "$STATE/postgres-started-by-us" ]]; then
  service postgresql stop >/dev/null || true
  rm -f "$STATE/postgres-started-by-us"
fi
git -C "$REPO_ROOT" worktree remove --force "$APP" 2>/dev/null || true
git -C "$REPO_ROOT" worktree prune
log "片付け完了。撮影結果は $STATE/out に残っています"
