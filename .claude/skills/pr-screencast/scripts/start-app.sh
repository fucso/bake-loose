#!/usr/bin/env bash
# PR head の backend / frontend を、ローカルの PostgreSQL・cargo・vite で起動する。
# on the web では Docker デーモンが無いため compose.yaml は使えない。
# 使い方: start-app.sh <pr-number>
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"
[[ -d "$APP" ]] || die "worktree がありません。先に prepare.sh を実行してください"

for port in "$BACKEND_PORT" "$FRONTEND_PORT" "$AUTH_PORT"; do
  if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
    die "ポート $port が使用中です。前回の起動が残っていれば stop-app.sh $PR を実行してください"
  fi
done

if ! pg_isready -q -h localhost; then
  log "PostgreSQL を起動"
  service postgresql start >/dev/null
  touch "$STATE/postgres-started-by-us"
  for _ in $(seq 30); do pg_isready -q -h localhost && break; sleep 1; done
fi

log "DB $DB_NAME を作り直してマイグレーションを適用"
su postgres -c "psql -qtAc \"SELECT 1 FROM pg_roles WHERE rolname='$DB_USER'\"" | grep -q 1 \
  || su postgres -c "psql -qc \"CREATE ROLE $DB_USER WITH LOGIN SUPERUSER PASSWORD '$DB_PASSWORD'\""
su postgres -c "psql -qc 'DROP DATABASE IF EXISTS $DB_NAME WITH (FORCE)'"
su postgres -c "psql -qc 'CREATE DATABASE $DB_NAME OWNER $DB_USER'"
for f in "$APP"/backend/migrations/*.sql; do
  psql -q -v ON_ERROR_STOP=1 "$DATABASE_URL" -f "$f" >/dev/null
done

log "backend をビルド"
export CARGO_TARGET_DIR="$STATE_ROOT/cargo-target"
(cd "$APP/backend" && cargo build -q)

log "frontend の依存を導入"
(cd "$APP/frontend" && pnpm install --frozen-lockfile --silent)

FIREBASE_TOOLS="$STATE_ROOT/firebase-tools"
if [[ ! -x "$FIREBASE_TOOLS/node_modules/.bin/firebase" ]]; then
  log "firebase-tools@$FIREBASE_TOOLS_VERSION を $FIREBASE_TOOLS に導入（リポジトリには追加しない）"
  npm install --silent --no-audit --no-fund --prefix "$FIREBASE_TOOLS" "firebase-tools@$FIREBASE_TOOLS_VERSION" >&2
fi

# setsid でプロセスグループを分け、stop-app.sh がグループごと止められるようにする
log "Auth エミュレーター、backend、frontend をバックグラウンドで起動"
# firebase.json のあるディレクトリで起動する必要があるので、サブシェルで cd してから（&& でつながずに）起動する
(
  cd "$APP/docker/firebase-emulator"
  setsid "$FIREBASE_TOOLS/node_modules/.bin/firebase" emulators:start --only auth --project "$FIREBASE_PROJECT_ID" \
    > "$STATE/auth-emulator.log" 2>&1 < /dev/null &
  echo $! > "$STATE/auth-emulator.pid"
)
DATABASE_URL="$DATABASE_URL" SERVER_PORT="$BACKEND_PORT" RUST_LOG=info \
  FIREBASE_PROJECT_ID="$FIREBASE_PROJECT_ID" FIREBASE_AUTH_EMULATOR_HOST="$AUTH_EMULATOR_HOST" \
  S3_ENDPOINT=http://localhost:9000 S3_PUBLIC_ENDPOINT=http://localhost:9000 S3_BUCKET=bake-loose \
  S3_ACCESS_KEY_ID=bakeloose S3_SECRET_ACCESS_KEY=bakeloose-secret \
  setsid "$CARGO_TARGET_DIR/debug/bake-loose" > "$STATE/backend.log" 2>&1 < /dev/null &
echo $! > "$STATE/backend.pid"
VITE_GRAPHQL_ENDPOINT="http://localhost:$BACKEND_PORT/graphql" \
  VITE_FIREBASE_PROJECT_ID="$FIREBASE_PROJECT_ID" VITE_FIREBASE_AUTH_EMULATOR_HOST="$AUTH_EMULATOR_HOST" \
  setsid pnpm --dir "$APP/frontend" exec vite --port "$FRONTEND_PORT" --strictPort > "$STATE/frontend.log" 2>&1 < /dev/null &
echo $! > "$STATE/frontend.pid"

wait_for() {
  local name="$1" logfile="$2"; shift 2
  for _ in $(seq 60); do "$@" >/dev/null 2>&1 && { log "$name 起動完了"; return; }; sleep 1; done
  tail -20 "$logfile" >&2
  die "$name が 60 秒以内に起動しませんでした（ログ: $logfile）"
}
wait_for "Auth エミュレーター" "$STATE/auth-emulator.log" curl -sf "http://localhost:$AUTH_PORT/"
# GraphQL はログイン必須なので、認証の対象外の /health で起動を確かめる
wait_for backend "$STATE/backend.log" curl -sf "http://localhost:$BACKEND_PORT/health"
wait_for frontend "$STATE/frontend.log" curl -sf "http://localhost:$FRONTEND_PORT/"
