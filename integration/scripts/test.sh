#!/usr/bin/env bash
# runner コンテナの中で結合シナリオを実行する。run.sh から呼ばれる。
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
rm -rf screenshots
pnpm install --frozen-lockfile --silent
exec pnpm exec playwright test --trace off "$@"
