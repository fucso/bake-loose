#!/usr/bin/env bash
# シナリオ（$RUNNER/screencast.spec.ts）を実行し、スクショと録画 GIF を出力ディレクトリにまとめる。
# 使い方: record.sh <pr-number>
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"
[[ -f "$RUNNER/screencast.spec.ts" ]] || die "シナリオがありません。先に prepare.sh を実行してください"

SHA="$(head_sha)"
OUT="$STATE/out/$(date -u +%Y%m%dT%H%M%SZ)-${SHA:0:7}"
mkdir -p "$OUT"
rm -rf "$RUNNER/test-results"

# 撮り直しのたびに前回の撮影データを消し、シナリオが毎回同じ前提から始まるようにする
log "DB の全テーブルを空にする"
psql -q -v ON_ERROR_STOP=1 "$DATABASE_URL" -c "DO \$\$ DECLARE t text; BEGIN
  SELECT string_agg(format('%I.%I', schemaname, tablename), ', ') INTO t FROM pg_tables WHERE schemaname = 'public';
  IF t IS NOT NULL THEN EXECUTE 'TRUNCATE ' || t || ' RESTART IDENTITY CASCADE'; END IF;
END \$\$"

# Auth エミュレーターのユーザーは消さない。シナリオはこのユーザーでログインし、users 行は最初のリクエストで作り直される
log "シナリオを実行（出力: $OUT）"
(cd "$RUNNER" && SCREENCAST_OUT="$OUT" BASE_URL="http://localhost:$FRONTEND_PORT" \
  GRAPHQL_URL="http://localhost:$BACKEND_PORT/graphql" FIREBASE_AUTH_EMULATOR_HOST="$AUTH_EMULATOR_HOST" \
  npx --no-install playwright test --reporter=list --trace off) \
  || die "シナリオが失敗しました。$RUNNER/test-results の error-context.md と動画を確認してください"

[[ -s "$OUT/shots.jsonl" ]] || die "スクショが 1 枚もありません。シナリオで shot() を呼んでください"

mapfile -t videos < <(find "$RUNNER/test-results" -name '*.webm' | sort)
(( ${#videos[@]} == 1 )) || die "録画は 1 本の想定ですが ${#videos[@]} 本あります。テストを 1 つにまとめてください"
cp "${videos[0]}" "$OUT/demo.webm"
ffmpeg -loglevel error -y -i "$OUT/demo.webm" \
  -vf "fps=12,scale=390:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse" "$OUT/demo.gif"

# 手順 6 の確認用に、スクショを撮影順に横 1 列に並べた一覧画像を作る（公開はしない）
mapfile -t shots < <(jq -r .file "$OUT/shots.jsonl")
inputs=(); filters=""; labels=""
for i in "${!shots[@]}"; do
  inputs+=(-i "$OUT/${shots[$i]}")
  filters+="[$i]scale=300:-1[v$i];"; labels+="[v$i]"
done
if (( ${#shots[@]} == 1 )); then
  ffmpeg -loglevel error -y "${inputs[@]}" -vf "scale=300:-1" "$OUT/contact-sheet.png"
else
  ffmpeg -loglevel error -y "${inputs[@]}" -filter_complex "${filters}${labels}hstack=${#shots[@]}" "$OUT/contact-sheet.png"
fi

size=$(stat -c %s "$OUT/demo.gif")
(( size < 10 * 1024 * 1024 )) || log "警告: GIF が ${size} bytes あります。シナリオの待ち時間を短くしてください"

echo "$OUT" > "$STATE/latest"
ls -1 "$OUT"
echo "確認用の一覧画像: $OUT/contact-sheet.png" >&2
echo "$OUT"
