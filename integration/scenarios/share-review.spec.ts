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

test("所有者がリンクを公開して別のユーザーと未ログインの人がレビューし、未ログインの星はログインするとアカウントに紐づく", async ({ page, browser, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await seedTrial(request, projectId, { name: "加水率65%", day: "2026-12-01", completedAt: "2026-12-02T18:00:00+09:00" })
  await createTrial(request, projectId, { name: "加水率68%" })
  await signIn(page)
  let link = ""

  await test.step("所有者が完成した試行を開き、星をつけて公開リンクをコピーする", async () => {
    await page.goto(`/projects/${projectId}`)
    await page.getByText("加水率68%", { exact: true }).click()
    await expect(page.getByRole("button", { name: "公開リンクをコピー" })).toHaveCount(0)
    await page.getByRole("link", { name: "← 戻る" }).click()

    await page.getByText("加水率65%", { exact: true }).click()
    await expect(page.getByRole("button", { name: "公開リンクをコピー" })).toBeVisible()
    await shot(page, "shared-trial/owner-completed-trial")

    await page.getByRole("radio", { name: `星${OWNER_RATING}` }).click()
    await page.getByRole("button", { name: "決定" }).click()
    await expect(page.getByRole("button", { name: "クリア" })).toBeEnabled()
    // navigator.clipboard は接続先が localhost かどうかで有無が変わり、headless では書き込みが拒否される。
    // どちらの接続先でも copy コマンドの経路を通し、copy 時の選択範囲を記録する
    await page.evaluate(() => {
      Object.defineProperty(navigator, "clipboard", { value: undefined })
      document.addEventListener("copy", () => {
        ;(window as unknown as { copiedText: string }).copiedText = document.activeElement instanceof HTMLTextAreaElement ? document.activeElement.value : ""
      })
    })
    await page.getByRole("button", { name: "公開リンクをコピー" }).click()
    await expect(page.getByText("コピーしました")).toBeVisible()
    await shot(page, "shared-trial/link-copied")
    link = await page.evaluate(() => (window as unknown as { copiedText: string }).copiedText)
    expect(link).toMatch(new RegExp(`/shared/${trialId}$`))
  })

  await test.step("別のユーザーが、ログインした状態でレビューする", async () => {
    const context = await browser.newContext()
    const other = await context.newPage()
    await signIn(other, USERS.reviewer)
    await other.goto(link)
    await expect(other.getByRole("heading", { name: "加水率65%" })).toBeVisible()
    await shot(other, "shared-trial/reviewer-opened")
    await other.getByRole("radio", { name: `星${REVIEWER_RATING}` }).click()
    await other.getByRole("button", { name: "決定" }).click()
    await expect(other.getByRole("button", { name: "クリア" })).toBeEnabled()
    await expect(other.getByRole("radio", { name: `星${REVIEWER_RATING}` })).toBeChecked()
    await shot(other, "shared-trial/reviewer-rated")
    await context.close()
  })

  const guestContext = await browser.newContext()
  const guest = await guestContext.newPage()

  await test.step("未ログインの人が、別のブラウザコンテキストでレビューする", async () => {
    await guest.goto(link)
    await expect(guest.getByRole("heading", { name: "加水率65%" })).toBeVisible()
    await expect(guest.getByRole("button", { name: "Google でログイン" })).toBeVisible()
    await expect(guest.getByText(/平均|他の人/)).toHaveCount(0)
    await shot(guest, "shared-trial/guest-opened")
    await guest.getByRole("radio", { name: `星${GUEST_RATING}` }).click()
    await guest.getByRole("button", { name: "決定" }).click()
    await expect(guest.getByRole("button", { name: "クリア" })).toBeEnabled()
    await expect(guest.getByRole("radio", { name: `星${GUEST_RATING}` })).toBeChecked()
    await shot(guest, "shared-trial/guest-rated")
  })

  await test.step("所有者のリストに、加重平均と件数が出る", async () => {
    await page.goto(`/projects/${projectId}`)
    await expect(page.getByText("★3.5 (3 件)")).toBeVisible()
    await shot(page, "shared-trial/owner-summary")
  })

  await test.step("未ログインだった人がログインしてもう一度開くと、つけた星が引き継がれている", async () => {
    await signIn(guest, USERS.guest)
    await guest.goto(link)
    await expect(guest.getByRole("radio", { name: `星${GUEST_RATING}` })).toBeChecked()
    await expect(guest.getByRole("link", { name: "プロジェクト一覧へ" })).toBeVisible()
    await shot(guest, "shared-trial/signed-in-carried-over")

    // 引き継ぎはレビューの持ち主が変わるだけで、所有者の集計は変わらない
    await page.reload()
    await expect(page.getByText("★3.5 (3 件)")).toBeVisible()
  })

  await test.step("ログアウトすると、つけた星が固定で表示され、変更にはログインが必要になる", async () => {
    await guest.goto("/projects")
    await guest.getByRole("button", { name: "アカウント" }).click()
    await guest.getByRole("menuitem", { name: "ログアウト" }).click()
    await expect(guest).toHaveURL(/\/login$/)
    await guest.goto(link)
    await expect(guest.getByText(REVIEWED_LOGIN_REQUIRED)).toBeVisible()
    await expect(guest.getByRole("img", { name: `このブラウザでつけた星: ${GUEST_RATING}` })).toBeVisible()
    await expect(guest.getByRole("radio")).toHaveCount(0)
    await shot(guest, "shared-trial/reviewed-login-required")
  })

  await guestContext.close()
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
