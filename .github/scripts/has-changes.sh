#!/usr/bin/env bash
set -euo pipefail

if [[ "$EVENT_NAME" == "pull_request" ]]; then
  range="$BASE_SHA...$HEAD_SHA"
else
  range="$BEFORE_SHA..$HEAD_SHA"
fi

# push の before は、ブランチの作成では全て 0 になり、force push では取得できないことがある
# rename 検出を切らないと、対象から外へ移したファイルが移動先の名前だけになる
if files="$(git diff --name-only --no-renames "$range" -- "$@")" && [[ -z "$files" ]]; then
  changed=false
else
  changed=true
fi

echo "changed=$changed" | tee -a "$GITHUB_OUTPUT"
