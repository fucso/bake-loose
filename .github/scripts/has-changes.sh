#!/usr/bin/env bash
set -euo pipefail

if [[ "$EVENT_NAME" == "pull_request" ]]; then
  range="$BASE_SHA...$HEAD_SHA"
else
  range="$BEFORE_SHA..$HEAD_SHA"
fi

# push の before は、ブランチの作成では全て 0 になり、force push では取得できないことがある
if files="$(git diff --name-only "$range" -- "$@")" && [[ -z "$files" ]]; then
  changed=false
else
  changed=true
fi

echo "changed=$changed" | tee -a "$GITHUB_OUTPUT"
