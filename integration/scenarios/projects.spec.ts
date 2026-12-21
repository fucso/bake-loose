import { setServerTime } from "../support/clock.ts"
import { resetDb } from "../support/db.ts"
import { createProject } from "../support/seed.ts"
import { shot } from "../support/shot.ts"
import { expect, test } from "../support/test.ts"

test.beforeEach(() => resetDb())

test("プロジェクト一覧: 空の状態から作成する", async ({ page }) => {
  setServerTime("2026-01-10T09:00:00+09:00")
  await page.goto("/")
  await expect(page.getByText("まだプロジェクトがありません")).toBeVisible()
  await shot(page, "projects/empty")

  await page.getByRole("button", { name: "+ 新規作成" }).first().click()
  await expect(page.getByRole("dialog")).toBeVisible()
  await page.getByLabel("プロジェクト名").fill("ナポリピッツァ")
  await shot(page, "projects/create-modal")

  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByRole("link", { name: "ナポリピッツァ" })).toBeVisible()
  await expect(page.getByRole("dialog")).toBeHidden()
  await shot(page, "projects/created")
})

test("プロジェクト一覧: 複数件を表示する", async ({ page, request }) => {
  setServerTime("2026-01-10T09:00:00+09:00")
  await createProject(request, "ナポリピッツァ")
  await createProject(request, "カンパーニュ")
  await createProject(request, "ベーグル")

  await page.goto("/")
  await expect(page.getByRole("link", { name: "ベーグル" })).toBeVisible()
  await shot(page, "projects/list")
})
