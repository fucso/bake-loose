#!/usr/bin/env bash
# 結合テスト用の compose を起動し、シナリオを実行して、終了する。
# スクショは integration/screenshots/ に出力される。引数は playwright test に渡す。
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../.."

# 追加の CA が要る環境（プロキシ越しなど）では、そのパスを EXTRA_CA_CERT_PATH で渡す。
# プロキシはホストの localhost にしか無いので、host ネットワークに切り替える。
files=(-f integration/compose.yaml)
if [[ -n "${EXTRA_CA_CERT_PATH:-}" ]]; then
  files+=(-f integration/compose.host.yaml)
  export IT_BUILD_NETWORK=host
  export IT_DB_HOST=localhost IT_BACKEND_HOST=localhost IT_FRONTEND_HOST=localhost IT_FIREBASE_HOST=localhost
  export IT_DB_PORT=55432 # 開発用 DB（5432）と衝突しない
  export IT_NODE_EXTRA_CA_CERTS=/usr/local/share/ca-certificates/extra-ca.crt
fi
# CI では、依存とイメージのキャッシュを使う（IT_CACHE_DIR は actions/cache が保存するディレクトリ）
if [[ -n "${IT_CACHE_DIR:-}" ]]; then
  files+=(-f integration/compose.ci.yaml)
  export IT_CACHE_SCOPE="${IT_CACHE_SCOPE:-default}"
  mkdir -p "$IT_CACHE_DIR"/{cargo,target,pnpm}
fi
compose() { docker compose "${files[@]}" "$@"; }

cleanup() {
  local status=$?
  # 失敗したときは、原因を追えるようにコンテナのログを出す
  [[ $status == 0 ]] || compose logs --no-color --tail 100 >&2 || true
  compose down >/dev/null 2>&1 || true
}
trap cleanup EXIT

compose up -d --build --wait
compose exec -T runner scripts/test.sh "$@"
