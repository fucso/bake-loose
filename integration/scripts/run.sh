#!/usr/bin/env bash
# 結合テスト用の compose を起動し、シナリオを実行して、終了する。
# スクショは integration/screenshots/ に出力される。引数は playwright test に渡す。
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."
files=(-f integration/compose.yaml)
# 追加の CA が要る環境では、そのパスを EXTRA_CA_CERT_PATH で渡す
[[ -z "${EXTRA_CA_CERT_PATH:-}" ]] || files+=(-f integration/compose.extra-ca.yaml)
compose() { docker compose "${files[@]}" "$@"; }

trap 'compose down >/dev/null 2>&1 || true' EXIT

compose up -d --build --wait
compose exec -T runner scripts/test.sh "$@"
