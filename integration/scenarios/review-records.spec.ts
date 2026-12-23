import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { signIn } from "../support/auth.ts"
import { resetDb } from "../support/db.ts"
import { createProject, createTrial, seedTrial } from "../support/seed.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(async ({ page }) => {
  resetDb()
  await signIn(page)
})

test("記録を見返す: 過去の試行と記録中の試行を行き来する", async ({ page, request }) => {
  setServerTime("2026-12-10T09:00:00+09:00")
  const projectId = await createProject(request, "ナポリピッツァ")
  await createProject(request, "カンパーニュ")
  await seedTrial(request, projectId, { name: "加水率65%", day: "2026-12-01", completedAt: "2026-12-02T18:00:00+09:00" })
  await seedTrial(request, projectId, { name: "加水率68%", memo: "前回より生地を柔らかくする", day: "2026-12-09" })
  await createTrial(request, projectId)

  await test.step("プロジェクトと試行の一覧", async () => {
    await page.goto("/")
    await expect(page.getByRole("link", { name: "カンパーニュ" })).toBeVisible()
    await shot(page, "projects/list")

    await page.getByRole("link", { name: "ナポリピッツァ" }).click()
    await expect(page.getByText("名称未設定の試行")).toBeVisible()
    await shot(page, "project-detail/trials-list")
  })

  await test.step("記録中の試行を開く", async () => {
    await page.getByText("加水率68%", { exact: true }).click()
    await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()
    await shot(page, "trial-detail/workbench")

    await page.getByRole("button", { name: /計量・ミキシング/ }).click()
    await expect(page.getByText("強力粉")).toBeVisible()
    await shot(page, "trial-detail/step-expanded")
  })

  await test.step("完了済みの試行を開く", async () => {
    await page.getByRole("link", { name: "← 戻る" }).click()
    await page.getByText("加水率65%", { exact: true }).click()
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toHaveCount(0)
    // 既知の不具合 #113: 開始済みの工程が「未着手」と表示される。現状の表示のまま撮る
    await shot(page, "trial-detail/completed-overview")

    await page.getByRole("button", { name: /一次発酵/ }).click()
    await expect(page.getByText("低温発酵")).toBeVisible()
    await expect(page.getByRole("button", { name: "パラメーター追加" })).toHaveCount(0)
    await shot(page, "trial-detail/completed-step-expanded")
  })

  await test.step("プロジェクト一覧へ戻る", async () => {
    await page.getByRole("link", { name: "← 戻る" }).click()
    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page).toHaveURL(/\/projects$/)
    await expect(page.getByRole("link", { name: "ナポリピッツァ" })).toBeVisible()
  })
})
