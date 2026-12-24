#!/usr/bin/env bash
# 本番の画面に埋め込む値を確かめる。欠けていると、ローカルの backend やデモ用の値につながるビルドになる
set -euo pipefail

failed=0
fail() {
  echo "::error::$1"
  failed=1
}
require() {
  [[ -n "${!1:-}" ]] || fail "GitHub の変数 $2 が設定されていない"
}

# 変数が空でも "/graphql" が残るため、空かどうかでは判定できない
[[ "${VITE_GRAPHQL_ENDPOINT:-}" == https://?*/graphql ]] || fail "GitHub の変数 BACKEND_URL が https:// の URL ではない"
require VITE_FIREBASE_PROJECT_ID GCP_PROJECT_ID
require VITE_FIREBASE_API_KEY FIREBASE_API_KEY
require VITE_FIREBASE_AUTH_DOMAIN FIREBASE_AUTH_DOMAIN
require CLOUDFLARE_WORKER_NAME CLOUDFLARE_WORKER_NAME
require CLOUDFLARE_ACCOUNT_ID CLOUDFLARE_ACCOUNT_ID
[[ "${VITE_FIREBASE_PROJECT_ID:-}" != demo-* ]] || fail "GitHub の変数 GCP_PROJECT_ID がエミュレーター用の demo- で始まる"
[[ -z "${VITE_FIREBASE_AUTH_EMULATOR_HOST:-}" ]] || fail "VITE_FIREBASE_AUTH_EMULATOR_HOST は本番のビルドに設定しない"

exit "$failed"
