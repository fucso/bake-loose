import { expect, type Page } from "@playwright/test"

import { FIREBASE_API_KEY, FIREBASE_AUTH_URL } from "./env.ts"

type GoogleAccount = { sub: string; email: string; name: string }
type EmulatorUser = { localId: string; email: string; displayName: string; idToken: string; refreshToken: string }

export const USERS = {
  main: { sub: "scenario-main", email: "scenario-main@example.com", name: "シナリオ 太郎" },
  reviewer: { sub: "scenario-reviewer", email: "scenario-reviewer@example.com", name: "シナリオ 花子" },
  guest: { sub: "scenario-guest", email: "scenario-guest@example.com", name: "シナリオ 次郎" },
} satisfies Record<string, GoogleAccount>

const base64url = (value: object) => Buffer.from(JSON.stringify(value)).toString("base64url")

// エミュレーターは署名なしの Google の ID トークンを受け付ける。同じ sub なら登録済みのユーザーを返し、未登録のときだけ作る
export const signInWithGoogle = async (account: GoogleAccount): Promise<EmulatorUser> => {
  const googleIdToken = `${base64url({ alg: "none" })}.${base64url({ ...account, email_verified: true })}.`
  const res = await fetch(`${FIREBASE_AUTH_URL}/identitytoolkit.googleapis.com/v1/accounts:signInWithIdp?key=${FIREBASE_API_KEY}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      postBody: `id_token=${googleIdToken}&providerId=google.com`,
      requestUri: "http://localhost",
      returnIdpCredential: true,
      returnSecureToken: true,
    }),
  })
  if (!res.ok) throw new Error(`エミュレーターにログインできませんでした: ${res.status} ${await res.text()}`)
  return res.json()
}

// ログインの操作はシナリオの本筋ではないので、画面では行わない。
// エミュレーターから受け取った資格情報を、Firebase SDK が永続化に使う IndexedDB に書き、次の読み込みで SDK に復元させる
export const signIn = async (page: Page, account: GoogleAccount = USERS.main) => {
  const user = await signInWithGoogle(account)
  await page.goto("/login")
  await page.evaluate(
    async ({ user, account, apiKey }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const open = indexedDB.open("firebaseLocalStorageDb", 1)
        open.onupgradeneeded = () => open.result.createObjectStore("firebaseLocalStorage", { keyPath: "fbase_key" })
        open.onsuccess = () => resolve(open.result)
        open.onerror = () => reject(open.error)
      })
      const now = Date.now()
      const value = {
        uid: user.localId,
        email: user.email,
        displayName: user.displayName,
        emailVerified: true,
        isAnonymous: false,
        providerData: [
          { providerId: "google.com", uid: account.sub, email: account.email, displayName: account.name, photoURL: null, phoneNumber: null },
        ],
        stsTokenManager: {
          refreshToken: user.refreshToken,
          accessToken: user.idToken,
          expirationTime: now + 3600 * 1000,
        },
        createdAt: String(now),
        lastLoginAt: String(now),
        apiKey,
        appName: "[DEFAULT]",
      }
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction("firebaseLocalStorage", "readwrite")
        tx.objectStore("firebaseLocalStorage").put({ fbase_key: `firebase:authUser:${apiKey}:[DEFAULT]`, value })
        tx.oncomplete = () => resolve()
        tx.onerror = () => reject(tx.error)
      })
      db.close()
    },
    { user, account, apiKey: FIREBASE_API_KEY },
  )
  await page.goto("/projects")
  await expect(page).toHaveURL(/\/projects$/)
  await expect(page.getByRole("button", { name: "Google でログイン" })).toHaveCount(0)
}
