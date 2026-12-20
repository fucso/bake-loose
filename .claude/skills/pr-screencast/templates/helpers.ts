// prepare.sh が毎回上書きする。シナリオから import して使う。
import type { APIRequestContext, BrowserContext, Page } from "@playwright/test"
import { appendFileSync, mkdirSync } from "node:fs"
import { join } from "node:path"
import { persistedUserRecord, signIn } from "./emulator-auth.mjs"

const OUT = process.env.SCREENCAST_OUT!

/**
 * 画面を撮影し、PR に載せるキャプションと一緒に記録する。
 * name は撮影順に並ぶよう "01-empty" のように番号から始める。
 */
export const shot = async (page: Page, name: string, caption: string) => {
  mkdirSync(OUT, { recursive: true })
  const file = `${name}.png`
  await page.screenshot({ path: join(OUT, file) })
  appendFileSync(join(OUT, "shots.jsonl"), JSON.stringify({ file, caption }) + "\n")
}

// 1 回の実行で同じユーザーとして動くよう、ログインは最初の 1 回だけ行う（エミュレーターを起動し直さない限り、同じ sub は同じユーザーになる）
let session: Promise<Awaited<ReturnType<typeof signIn>>> | undefined
const emulatorSession = () => (session ??= signIn())

/**
 * page.goto の前に呼ぶ。Firebase Web SDK が IndexedDB に保存するログイン状態を、ページの読み込み前に書き込む。
 * 書き込みはタブごとに 1 回だけ行う。ログアウト後のリロードや page.goto でログイン状態に戻らないようにするため。
 * /login の画面操作を撮るときは呼ばない。
 */
export const login = async (context: BrowserContext) => {
  const record = persistedUserRecord(await emulatorSession())
  await context.addInitScript((record) => {
    if (sessionStorage.getItem("screencast-login-written")) return
    sessionStorage.setItem("screencast-login-written", "1")
    const open = indexedDB.open("firebaseLocalStorageDb", 1)
    open.onupgradeneeded = () => open.result.createObjectStore("firebaseLocalStorage", { keyPath: "fbase_key" })
    open.onsuccess = () => {
      const store = open.result.transaction("firebaseLocalStorage", "readwrite").objectStore("firebaseLocalStorage")
      store.put(record)
    }
  }, record)
}

/** backend の GraphQL を直接呼ぶ。撮影の前提データの投入に使う */
export const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
  const { idToken } = await emulatorSession()
  const res = await request.post(process.env.GRAPHQL_URL!, {
    headers: { authorization: `Bearer ${idToken}` },
    data: { query, variables },
  })
  const json = await res.json()
  if (json.errors) throw new Error(JSON.stringify(json.errors))
  return json.data as T
}

/** 録画を見る人が追えるよう、操作の合間に入れる間 */
export const pause = (page: Page, ms = 600) => page.waitForTimeout(ms)
