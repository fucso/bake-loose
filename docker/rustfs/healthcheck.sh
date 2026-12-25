#!/bin/sh
# イメージの entrypoint は、サーバーが応答し始めてからバケットを作る。buckets.json のバケットがすべて見えるまで healthy にしない
set -eu

port="${RUSTFS_ADDRESS##*:}"
for bucket in $(jq -r '.[]' /etc/rustfs/bootstrap/buckets.json); do
  curl -fsS -o /dev/null --head --aws-sigv4 aws:amz:us-east-1:s3 \
    --user "$RUSTFS_ACCESS_KEY:$RUSTFS_SECRET_KEY" "http://127.0.0.1:$port/$bucket"
done
