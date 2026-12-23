import { expect, type Page } from "@playwright/test"

import { FIREBASE_API_KEY, FIREBASE_AUTH_URL } from "./env.ts"

type EmulatorUser = { localId: string; email: string; idToken: string; refreshToken: string }

const createEmulatorUser = async (): Promise<EmulatorUser> => {
  const res = await fetch(`${FIREBASE_AUTH_URL}/identitytoolkit.googleapis.com/v1/accounts:signUp?key=${FIREBASE_API_KEY}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email: `scenario-${crypto.randomUUID()}@example.com`, password: "password", returnSecureToken: true }),
  })
  if (!res.ok) throw new Error(`エミュレーターにユーザーを作れませんでした: ${res.status} ${await res.text()}`)
  return res.json()
}

// シードと画面が同じユーザーのデータを扱うように、1 回の実行で 1 人のユーザーを使い回す
let user: Promise<EmulatorUser> | undefined
export const emulatorUser = () => (user ??= createEmulatorUser())

// ログインの操作はシナリオの本筋ではないので、画面では行わない。
// エミュレーターに作ったユーザーの資格情報を、Firebase SDK が永続化に使う IndexedDB に書き、次の読み込みで SDK に復元させる
export const signIn = async (page: Page) => {
  const user = await emulatorUser()
  await page.goto("/login")
  await page.evaluate(
    async ({ user, apiKey }) => {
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
        emailVerified: false,
        isAnonymous: false,
        providerData: [],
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
    { user, apiKey: FIREBASE_API_KEY },
  )
  await page.goto("/projects")
  await expect(page).toHaveURL(/\/projects$/)
  await expect(page.getByRole("button", { name: "Google でログイン" })).toHaveCount(0)
}
