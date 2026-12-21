// Firebase Auth エミュレーターに偽の Google アカウントでログインする。同じ sub は、エミュレーターを起動している間は同じユーザー（localId）になる。再起動すると別の localId になる。
import { fileURLToPath } from "node:url"

export const AUTH_EMULATOR_HOST = process.env.FIREBASE_AUTH_EMULATOR_HOST ?? "localhost:9099"
export const FIREBASE_API_KEY = process.env.VITE_FIREBASE_API_KEY ?? "demo-api-key"
export const SCREENCAST_USER = { sub: "screencast-user", email: "screencast@example.com" }

const base64url = (value) => Buffer.from(JSON.stringify(value)).toString("base64url")

/** エミュレーターが受け付ける、署名なしの Google の ID トークンで signInWithIdp を呼ぶ */
export const signIn = async ({
  host = AUTH_EMULATOR_HOST,
  apiKey = FIREBASE_API_KEY,
  user = SCREENCAST_USER,
} = {}) => {
  const googleIdToken = `${base64url({ alg: "none" })}.${base64url({ ...user, email_verified: true })}.`
  const res = await fetch(`http://${host}/identitytoolkit.googleapis.com/v1/accounts:signInWithIdp?key=${apiKey}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      postBody: `id_token=${googleIdToken}&providerId=google.com`,
      requestUri: "http://localhost",
      returnIdpCredential: true,
      returnSecureToken: true,
    }),
  })
  const json = await res.json()
  if (!res.ok) throw new Error(`Auth エミュレーター ${host} へのログインに失敗: ${JSON.stringify(json)}`)
  return json
}

/** Firebase Web SDK が IndexedDB に保存するログイン済みユーザーの形。ブラウザを最初からログイン済みにするために使う */
export const persistedUserRecord = (session, apiKey = FIREBASE_API_KEY) => ({
  fbase_key: `firebase:authUser:${apiKey}:[DEFAULT]`,
  value: {
    uid: session.localId,
    email: session.email,
    emailVerified: true,
    isAnonymous: false,
    providerData: [
      { providerId: "google.com", uid: session.federatedId.split("/").pop(), email: session.email, displayName: null, photoURL: null, phoneNumber: null },
    ],
    stsTokenManager: {
      refreshToken: session.refreshToken,
      accessToken: session.idToken,
      expirationTime: Date.now() + Number(session.expiresIn) * 1000,
    },
    createdAt: String(Date.now()),
    lastLoginAt: String(Date.now()),
    apiKey,
    appName: "[DEFAULT]",
  },
})

/**
 * page.goto の前に呼ぶ。ログイン状態を、ページの読み込み前に IndexedDB へ書き込む。
 * 書き込みはタブごとに 1 回だけ行う。ログアウト後のリロードや page.goto でログイン状態に戻らないようにするため。
 */
export const installLogin = async (context, session) => {
  await context.addInitScript((record) => {
    if (sessionStorage.getItem("emulator-login-written")) return
    sessionStorage.setItem("emulator-login-written", "1")
    const open = indexedDB.open("firebaseLocalStorageDb", 1)
    open.onupgradeneeded = () => open.result.createObjectStore("firebaseLocalStorage", { keyPath: "fbase_key" })
    open.onsuccess = () => {
      const store = open.result.transaction("firebaseLocalStorage", "readwrite").objectStore("firebaseLocalStorage")
      store.put(record)
    }
  }, persistedUserRecord(session))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const what = process.argv[2] ?? "token"
  const session = await signIn()
  if (what === "token") console.log(session.idToken)
  else if (what === "uid") console.log(session.localId)
  else {
    console.error("使い方: emulator-auth.mjs [token|uid]")
    process.exit(1)
  }
}
