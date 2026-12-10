// prepare.sh が毎回上書きする。シナリオから import して使う。
import type { APIRequestContext, Page } from "@playwright/test"
import { appendFileSync, mkdirSync } from "node:fs"
import { join } from "node:path"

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

/** backend の GraphQL を直接呼ぶ。撮影の前提データの投入に使う */
export const gql = async <T>(request: APIRequestContext, query: string, variables?: object): Promise<T> => {
  const res = await request.post(process.env.GRAPHQL_URL!, { data: { query, variables } })
  const json = await res.json()
  if (json.errors) throw new Error(JSON.stringify(json.errors))
  return json.data as T
}

/** 録画を見る人が追えるよう、操作の合間に入れる間 */
export const pause = (page: Page, ms = 600) => page.waitForTimeout(ms)
