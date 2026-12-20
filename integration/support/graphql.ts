import type { Page, Request } from "@playwright/test"

import { GRAPHQL_URL } from "./env.ts"

const operationOf = (request: Request): string | undefined => {
  try {
    return request.postDataJSON()?.operationName
  } catch {
    return undefined
  }
}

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

export const abortOperation = (page: Page, operationName: string) =>
  page.route(GRAPHQL_URL, (route) =>
    operationOf(route.request()) === operationName ? route.abort() : route.fallback(),
  )

export const rejectOperation = (page: Page, operationName: string, message: string) =>
  page.route(GRAPHQL_URL, (route) =>
    operationOf(route.request()) === operationName
      ? route.fulfill({
          json: { data: null, errors: [{ message }] },
          headers: { "access-control-allow-origin": "*" },
        })
      : route.fallback(),
  )
