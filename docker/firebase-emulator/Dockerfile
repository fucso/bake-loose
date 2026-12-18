FROM node:22-alpine

RUN npm install -g firebase-tools@14

WORKDIR /firebase

COPY firebase.json ./

EXPOSE 9099

CMD ["firebase", "emulators:start", "--only", "auth", "--project", "demo-bake-loose"]
