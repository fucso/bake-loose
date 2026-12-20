#!/usr/bin/env bash
# runner コンテナの中で結合シナリオを実行し、スクショを integration/screenshots/ に出力する。
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
rm -rf screenshots
pnpm install --frozen-lockfile --silent
exec pnpm exec playwright test --trace off "$@"
