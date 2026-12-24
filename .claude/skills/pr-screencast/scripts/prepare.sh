#!/usr/bin/env bash
# PR の情報取得、PR head の worktree 作成、Playwright ランナーの準備を行う。
# 使い方: prepare.sh <pr-number>
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"

log "PR #$PR の情報を REST API で取得"
gh api "repos/$REPO/pulls/$PR" > "$STATE/pr.json"
gh api "repos/$REPO/pulls/$PR/files?per_page=100" --jq '[.[].filename]' > "$STATE/files.json"
gh api "repos/$REPO/issues/$PR" --jq '[.labels[].name]' > "$STATE/labels.json"
SHA="$(head_sha)"

log "PR head ($SHA) の worktree を $APP に作成"
git -C "$REPO_ROOT" fetch -q origin "pull/$PR/head"
git -C "$REPO_ROOT" worktree remove --force "$APP" 2>/dev/null || rm -rf "$APP"
git -C "$REPO_ROOT" worktree prune
git -C "$REPO_ROOT" worktree add -q --detach "$APP" "$SHA"

# 事前インストール済みの Chromium と同じ版の @playwright/test を使う（版がずれるとブラウザが見つからない）
PW_VERSION="$(node -p "require('playwright/package.json').version")"
mkdir -p "$RUNNER"
if [[ "$(node -p "try{require('$RUNNER/node_modules/@playwright/test/package.json').version}catch{''}")" != "$PW_VERSION" ]]; then
  log "@playwright/test@$PW_VERSION を $RUNNER に導入（リポジトリには追加しない）"
  printf '{ "name": "pr-screencast-runner", "private": true, "type": "module" }\n' > "$RUNNER/package.json"
  npm install --silent --no-audit --no-fund --prefix "$RUNNER" "@playwright/test@$PW_VERSION" >&2
fi
cp "$SKILL_DIR/scripts/emulator-auth.mjs" "$RUNNER/"
cp "$SKILL_DIR/templates/playwright.config.ts" "$SKILL_DIR/templates/helpers.ts" "$SKILL_DIR/templates/seed.ts" "$RUNNER/"
if [[ ! -f "$RUNNER/screencast.spec.ts" ]]; then
  cp "$SKILL_DIR/templates/screencast.spec.ts" "$RUNNER/"
fi

jq -n --slurpfile pr "$STATE/pr.json" --slurpfile files "$STATE/files.json" --slurpfile labels "$STATE/labels.json" '{
  title: $pr[0].title, head: $pr[0].head.ref, sha: $pr[0].head.sha,
  labels: $labels[0], files: $files[0]
}'
echo "app:  $APP" >&2
echo "spec: $RUNNER/screencast.spec.ts" >&2
