#!/usr/bin/env bash
# 直近の撮影結果を assets ブランチに push し、raw URL の取得可否を確認する。
# API ではユーザー添付（user-attachments）にアップロードできないため、リポジトリ内のブランチに置く。
# 使い方: publish.sh <pr-number>
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"
OUT="$(latest_out)"

[[ "$(gh api "repos/$REPO" --jq .private)" == false ]] \
  || die "private リポジトリでは raw URL の画像が PR に表示されないため、この方式は使えません"

DEST="pr-screencasts/pr-$PR/$(basename "$OUT")"
WT="$STATE/assets-wt"
TMP_BRANCH="pr-screencast-assets-$PR"

cleanup() {
  git -C "$REPO_ROOT" worktree remove --force "$WT" 2>/dev/null || true
  git -C "$REPO_ROOT" branch -D "$TMP_BRANCH" >/dev/null 2>&1 || true
}
trap cleanup EXIT
cleanup

if git -C "$REPO_ROOT" ls-remote --exit-code --heads origin "$ASSETS_BRANCH" >/dev/null; then
  git -C "$REPO_ROOT" fetch -q origin "$ASSETS_BRANCH"
  git -C "$REPO_ROOT" worktree add -q --detach "$WT" FETCH_HEAD
else
  # 初回はアプリのコードを含まない空の orphan ブランチから始める
  git -C "$REPO_ROOT" worktree add -q --orphan -b "$TMP_BRANCH" "$WT"
fi

# 公開するのはシナリオで撮ったスクショと録画だけ（確認用の contact-sheet.png などは含めない）
mapfile -t FILES < <(jq -r .file "$OUT/shots.jsonl")
FILES+=(demo.gif)
mkdir -p "$WT/$DEST"
for f in "${FILES[@]}" shots.jsonl; do cp "$OUT/$f" "$WT/$DEST/"; done
git -C "$WT" add "$DEST"
git -C "$WT" commit -q -m "pr-screencast: PR #$PR $(basename "$OUT")"

for attempt in 1 2 3; do
  git -C "$WT" push -q origin "HEAD:refs/heads/$ASSETS_BRANCH" && break
  (( attempt < 3 )) || die "assets ブランチへの push に失敗しました"
  log "push が競合したので取り込み直して再試行 ($attempt)"
  git -C "$WT" fetch -q origin "$ASSETS_BRANCH"
  git -C "$WT" rebase -q FETCH_HEAD
done

BASE="https://raw.githubusercontent.com/$REPO/$ASSETS_BRANCH/$DEST"
for f in "${FILES[@]}"; do
  url="$BASE/$f"
  for _ in $(seq 10); do curl -sfo /dev/null "$url" && continue 2; sleep 3; done
  die "$url を取得できません"
done
echo "$BASE" > "$OUT/asset-base.txt"
echo "$BASE"
