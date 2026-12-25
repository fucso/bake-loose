import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { signIn, USERS } from "../support/auth.ts"
import { resetDb } from "../support/db.ts"
import { createProject, createTrial, seedTrial } from "../support/seed.ts"
import { shot } from "../support/shot.ts"

const OWNER_RATING = 5
const REVIEWER_RATING = 3
const GUEST_RATING = 1
const OWN_REVIEW_WEIGHT = 2
const REVIEWED_LOGIN_REQUIRED = "このブラウザからはレビュー済みです。変更するにはログインしてください"

test.beforeEach(() => {
  resetDb()
  setServerTime("2026-12-10T09:00:00+09:00")
})

test("所有者がリンクをコピーし、別のユーザーと未ログインの人がレビューすると、所有者のリストに集計が出る", async ({ page, browser, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await seedTrial(request, projectId, { name: "加水率65%", day: "2026-12-01", completedAt: "2026-12-02T18:00:00+09:00" })
  await createTrial(request, projectId, { name: "加水率68%" })
  await signIn(page)

  await page.goto(`/projects/${projectId}`)
  await page.getByText("加水率68%", { exact: true }).click()
  await expect(page.getByRole("button", { name: "共有リンクをコピー" })).toHaveCount(0)
  await page.getByRole("link", { name: "← 戻る" }).click()

  await page.getByText("加水率65%", { exact: true }).click()
  await page.getByRole("radio", { name: `星${OWNER_RATING}` }).click()
  await page.getByRole("button", { name: "決定" }).click()
  await expect(page.getByRole("button", { name: "クリア" })).toBeEnabled()
  // テストの接続先は HTTPS でも localhost でもなく、クリップボードの API を読めないため、copy 時の選択範囲を記録する
  await page.evaluate(() => {
    document.addEventListener("copy", () => {
      ;(window as unknown as { copiedText: string }).copiedText = document.activeElement instanceof HTMLTextAreaElement ? document.activeElement.value : ""
    })
  })
  await page.getByRole("button", { name: "共有リンクをコピー" }).click()
  await expect(page.getByText("共有リンクをコピーしました")).toBeVisible()
  const link = await page.evaluate(() => (window as unknown as { copiedText: string }).copiedText)
  expect(link).toMatch(new RegExp(`/shared/${trialId}$`))

  await test.step("別のユーザーが、ログインした状態でレビューする", async () => {
    const context = await browser.newContext()
    const other = await context.newPage()
    await signIn(other, USERS.reviewer)
    await other.goto(link)
    await expect(other.getByRole("heading", { name: "加水率65%" })).toBeVisible()
    await other.getByRole("radio", { name: `星${REVIEWER_RATING}` }).click()
    await other.getByRole("button", { name: "決定" }).click()
    await expect(other.getByRole("button", { name: "クリア" })).toBeEnabled()
    await expect(other.getByRole("radio", { name: `星${REVIEWER_RATING}` })).toBeChecked()
    await context.close()
  })

  await test.step("未ログインの人が、別のブラウザコンテキストでレビューする", async () => {
    const context = await browser.newContext()
    const guest = await context.newPage()
    await guest.goto(link)
    await expect(guest.getByRole("heading", { name: "加水率65%" })).toBeVisible()
    await expect(guest.getByText("ログインしなくても星をつけられます", { exact: false })).toBeVisible()
    await expect(guest.getByText(/平均|他の人/)).toHaveCount(0)
    await guest.getByRole("radio", { name: `星${GUEST_RATING}` }).click()
    await guest.getByRole("button", { name: "決定" }).click()
    await expect(guest.getByRole("button", { name: "クリア" })).toBeEnabled()
    await expect(guest.getByRole("radio", { name: `星${GUEST_RATING}` })).toBeChecked()
    await shot(guest, "shared-trial/guest-rated")
    await context.close()
  })

  await test.step("所有者のリストに、加重平均と件数が出る", async () => {
    await page.goto(`/projects/${projectId}`)
    await expect(page.getByText("★3.5 (3 件)")).toBeVisible()
  })
})

test("未ログインでレビューしてからログインすると星が引き継がれ、ログアウトするとレビュー済みの案内が出る", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await seedTrial(request, projectId, { name: "加水率65%", day: "2026-12-01", completedAt: "2026-12-02T18:00:00+09:00" })
  const shared = `/shared/${trialId}`

  await page.goto(shared)
  await page.getByRole("radio", { name: "星4" }).click()
  await page.getByRole("button", { name: "決定" }).click()
  await expect(page.getByRole("button", { name: "クリア" })).toBeEnabled()
  await expect(page.getByRole("radio", { name: "星4" })).toBeChecked()

  await test.step("ログインしてもう一度開くと、つけた星が引き継がれている", async () => {
    await signIn(page)
    await page.goto(shared)
    await expect(page.getByRole("radio", { name: "星4" })).toBeChecked()
    await expect(page.getByRole("link", { name: "プロジェクト一覧へ" })).toBeVisible()
  })

  await test.step("ログアウトすると、レビュー済みでログインが必要という案内が出る", async () => {
    await page.goto("/projects")
    await page.getByRole("button", { name: "アカウント" }).click()
    await page.getByRole("menuitem", { name: "ログアウト" }).click()
    await expect(page).toHaveURL(/\/login$/)
    await page.goto(shared)
    await expect(page.getByText(REVIEWED_LOGIN_REQUIRED)).toBeVisible()
    await expect(page.getByRole("radio")).toHaveCount(0)
    await shot(page, "shared-trial/reviewed-login-required")
  })
})

test("存在しない試行と完成していない試行は、同じ見つからない表示になる", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const inProgress = await createTrial(request, projectId, { name: "加水率68%" })

  await page.goto(`/shared/${inProgress}`)
  await expect(page.getByText("指定された試行が見つかりません")).toBeVisible()
  await expect(page.getByRole("link", { name: "プロジェクト一覧へ" })).toHaveCount(0)

  await page.goto("/shared/00000000-0000-4000-8000-000000000000")
  await expect(page.getByText("指定された試行が見つかりません")).toBeVisible()
})
