FROM node:22-alpine

# 追加の CA（任意）。プロキシ越しの環境などで compose の secret "ca" が渡されたときだけ、npm に信頼させる
RUN --mount=type=secret,id=ca,required=false \
    if [ -s /run/secrets/ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/ca; fi \
    && npm install -g firebase-tools@14

WORKDIR /firebase

COPY firebase.json ./

EXPOSE 9099

CMD ["firebase", "emulators:start", "--only", "auth", "--project", "demo-bake-loose"]
