FROM mcr.microsoft.com/playwright:v1.63.0-noble

# 追加の CA（任意）。プロキシ越しの環境などで compose の secret "ca" が渡されたときだけ、信頼ストアに加える
ARG NODE_EXTRA_CA_CERTS
RUN --mount=type=secret,id=ca,required=false \
    if [ -s /run/secrets/ca ]; then \
      mkdir -p /usr/local/share/ca-certificates \
      && cp /run/secrets/ca /usr/local/share/ca-certificates/extra-ca.crt \
      && cat /run/secrets/ca >> /etc/ssl/certs/ca-certificates.crt \
      && sed -i 's|http://|https://|' /etc/apt/sources.list.d/*.sources; \
    fi

RUN apt-get update && apt-get install -y postgresql-client \
    && rm -rf /var/lib/apt/lists/*
RUN corepack enable && corepack prepare pnpm@10 --activate

WORKDIR /work
