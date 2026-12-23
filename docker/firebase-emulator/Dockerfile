FROM node:22-alpine

# 追加の CA（任意）。プロキシ越しの環境などで compose の secret "ca" が渡されたときだけ、信頼ストアに加える
ARG NODE_EXTRA_CA_CERTS
RUN --mount=type=secret,id=ca,required=false \
    if [ -s /run/secrets/ca ]; then \
      mkdir -p /usr/local/share/ca-certificates \
      && cp /run/secrets/ca /usr/local/share/ca-certificates/extra-ca.crt \
      && cat /run/secrets/ca >> /etc/ssl/certs/ca-certificates.crt; \
    fi

RUN npm install -g firebase-tools@14

WORKDIR /firebase

COPY firebase.json ./

EXPOSE 9099

CMD ["firebase", "emulators:start", "--only", "auth", "--project", "demo-bake-loose"]
