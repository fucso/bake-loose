# ===== 開発環境用ステージ =====
FROM node:22-alpine AS development

WORKDIR /app

# 追加の CA（任意）。プロキシ越しの環境などで compose の secret "ca" が渡されたときだけ、信頼ストアに加える
ARG NODE_EXTRA_CA_CERTS
RUN --mount=type=secret,id=ca,required=false \
    if [ -s /run/secrets/ca ]; then \
      mkdir -p /usr/local/share/ca-certificates \
      && cp /run/secrets/ca /usr/local/share/ca-certificates/extra-ca.crt \
      && cat /run/secrets/ca >> /etc/ssl/certs/ca-certificates.crt; \
    fi

# pnpm を有効化
RUN corepack enable && corepack prepare pnpm@10 --activate

# 依存関係ファイルをコピー
COPY package.json pnpm-lock.yaml* ./

# 依存関係をインストール
RUN pnpm install

EXPOSE 3000

# Vite 開発サーバー（ホットリロード）
CMD ["pnpm", "dev", "--host", "0.0.0.0"]
