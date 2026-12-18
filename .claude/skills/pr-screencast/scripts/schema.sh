#!/usr/bin/env bash
# 起動中の backend の GraphQL から、前提データの投入に使う mutation と入力型を一覧する。
# PR で API が変わっていることがあるので、templates/seed.ts の関数が合うかをこれで確かめる。
# 使い方: schema.sh <pr-number>   （start-app.sh の後に実行する）
source "$(dirname "$0")/lib.sh"
init_state "${1:-}"

QUERY='{ __schema { mutationType { fields { name args { name type { ...T } } type { ...T } } }
  types { name kind inputFields { name type { ...T } } } } }
fragment T on __Type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }'

# backend はログイン必須。シナリオと同じ Auth エミュレーターのユーザーのトークンを付ける
TOKEN="$(node "$SKILL_DIR/scripts/emulator-auth.mjs" token)" || die "Auth エミュレーターにログインできません。先に start-app.sh $PR を実行してください"

curl -sf "http://localhost:$BACKEND_PORT/graphql" -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" \
  -d "$(jq -n --arg q "$QUERY" '{query: $q}')" \
  | jq -r '
    def t: if .kind == "NON_NULL" then (.ofType | t) + "!" elif .kind == "LIST" then "[" + (.ofType | t) + "]" else .name end;
    .data.__schema as $s
    | "# mutations",
      ($s.mutationType.fields[] | "\(.name)(\([.args[] | "\(.name): \(.type | t)"] | join(", "))): \(.type | t)"),
      "", "# input types",
      ($s.types[] | select(.kind == "INPUT_OBJECT" and (.name | startswith("__") | not))
        | "\(.name) { \([.inputFields[] | "\(.name): \(.type | t)"] | join(", ")) }")' \
  || die "backend に接続できません。先に start-app.sh $PR を実行してください"
