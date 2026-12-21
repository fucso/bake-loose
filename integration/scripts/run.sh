#!/usr/bin/env bash
# 結合テスト用の compose を起動し、シナリオを実行して、終了する。
# スクショは integration/screenshots/ に出力される。引数は playwright test に渡す。
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
compose() { docker compose -f integration/compose.yaml "$@"; }

trap 'compose down >/dev/null 2>&1 || true' EXIT

compose up -d --build --wait
compose exec -T runner scripts/test.sh "$@"
