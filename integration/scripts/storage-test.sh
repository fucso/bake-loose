#!/usr/bin/env bash
# backend コンテナの中で、固定時刻に従うストレージのテストを実行する。標準入力で渡す:
#   docker compose -f integration/compose.yaml exec -T backend bash -s < integration/scripts/storage-test.sh
# テストのプロセスだけに libfaketime を読み込ませる。cargo のビルドはファイルの更新時刻を見るため、本当の時刻で動かす
set -euo pipefail

bin="$(cargo test --test object_storage --no-run --message-format=json \
  | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1)"
LD_PRELOAD="$(ls /usr/lib/*/faketime/libfaketime.so.1)" "$bin" --ignored --exact presigned_url_expires_on_the_fixed_clock
