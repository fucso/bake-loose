#!/usr/bin/env bash
set -euo pipefail

failed=0
fail() {
  echo "::error::$1"
  failed=1
}
require() {
  [[ -n "${!1:-}" ]] || fail "GitHub の変数 $2 が設定されていない"
}

[[ "${BACKEND_URL:-}" == https://?* && "$BACKEND_URL" != */ ]] || fail "GitHub の変数 BACKEND_URL が、末尾に / のない https:// の URL ではない"
require VITE_FIREBASE_PROJECT_ID GCP_PROJECT_ID
require VITE_FIREBASE_API_KEY FIREBASE_API_KEY
require VITE_FIREBASE_AUTH_DOMAIN FIREBASE_AUTH_DOMAIN
require CLOUDFLARE_WORKER_NAME CLOUDFLARE_WORKER_NAME
require CLOUDFLARE_ACCOUNT_ID CLOUDFLARE_ACCOUNT_ID
[[ "${VITE_FIREBASE_PROJECT_ID:-}" != demo-* ]] || fail "GitHub の変数 GCP_PROJECT_ID がエミュレーター用の demo- で始まる"
[[ -z "${VITE_FIREBASE_AUTH_EMULATOR_HOST:-}" ]] || fail "VITE_FIREBASE_AUTH_EMULATOR_HOST は本番のビルドに設定しない"

exit "$failed"
