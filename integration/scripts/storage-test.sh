#!/usr/bin/env bash
# テストのプロセスだけに libfaketime を読み込ませる。cargo のビルドはファイルの更新時刻を見るため、本当の時刻で動かす
set -euo pipefail

bin="$(cargo test --test object_storage --no-run --message-format=json \
  | grep '"name":"object_storage"' \
  | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p')"
LD_PRELOAD="$(ls /usr/lib/*/faketime/libfaketime.so.1)" "$bin" --ignored --exact presigned_url_expires_on_the_fixed_clock
