import type { Page, Request } from "@playwright/test"

import { GRAPHQL_URL } from "./env.ts"

const operationOf = (request: Request): string | undefined => {
  try {
    return request.postDataJSON()?.operationName
  } catch {
    return undefined
  }
}

/** 指定した操作の応答を、返り値の関数を呼ぶまで止める。読み込み中の画面を撮るために使う */
export const holdOperation = async (page: Page, operationName: string) => {
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(GRAPHQL_URL, async (route) => {
    if (operationOf(route.request()) !== operationName) return route.fallback()
    await gate
    await route.continue()
  })
  return release
}

/** 指定した操作をネットワークエラーにする。取得失敗の画面を撮るために使う */
export const abortOperation = (page: Page, operationName: string) =>
  page.route(GRAPHQL_URL, (route) =>
    operationOf(route.request()) === operationName ? route.abort() : route.fallback(),
  )

/** 指定した操作に GraphQL エラーを返す。送信の失敗表示を撮るために使う */
export const rejectOperation = (page: Page, operationName: string, message: string) =>
  page.route(GRAPHQL_URL, (route) =>
    operationOf(route.request()) === operationName
      ? route.fulfill({
          json: { data: null, errors: [{ message }] },
          headers: { "access-control-allow-origin": "*" },
        })
      : route.fallback(),
  )
