# glibc 版のイメージを使う。標準のイメージは Alpine（musl）で、libfaketime を読み込めない
FROM rustfs/rustfs:1.1.0-glibc

# 結合テストで時刻を固定するため。アーキテクチャによらない場所（/usr/local/lib）から LD_PRELOAD で読み込む
USER root
RUN apt-get update \
    && apt-get install -y --no-install-recommends libfaketime \
    && rm -rf /var/lib/apt/lists/* \
    && ln -s /usr/lib/*/faketime/libfaketime.so.1 /usr/local/lib/libfaketime.so.1
USER rustfs

# 起動時にイメージの entrypoint が buckets.json のバケットを作る（既にあれば何もしない）
COPY --chown=rustfs:rustfs bootstrap /etc/rustfs/bootstrap
COPY --chmod=755 healthcheck.sh /usr/local/bin/healthcheck.sh
