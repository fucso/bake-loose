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

test("完成した試行に星をつけ、リストで評価を見比べる", async ({ page, request }) => {
  setServerTime("2026-12-10T09:00:00+09:00")
  const projectId = await createProject(request, "ナポリピッツァ")
  await seedTrial(request, projectId, { name: "加水率65%", day: "2026-12-01", completedAt: "2026-12-02T18:00:00+09:00" })
  await createTrial(request, projectId, { name: "加水率68%" })

  await test.step("未レビューの完成した試行は、星0と区別して表示される", async () => {
    await page.goto(`/projects/${projectId}`)
    await expect(page.getByText("レビューなし ・ 自分 未レビュー ・ 他の人 0件")).toBeVisible()
    await shot(page, "project-detail/trials-unreviewed")
  })

  await test.step("詳細画面で星をつける。完成していない試行には操作が出ない", async () => {
    await page.getByText("加水率68%", { exact: true }).click()
    await expect(page.getByRole("radio")).toHaveCount(0)
    await page.getByRole("link", { name: "← 戻る" }).click()

    await page.getByText("加水率65%", { exact: true }).click()
    await page.getByRole("radio", { name: "星5" }).click()
    await expect(page.getByRole("radio", { name: "星5" })).toBeChecked()
    await shot(page, "trial-detail/rated")
  })

  await test.step("リストに戻ると新しい値が表示され、リロードしても残る", async () => {
    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page.getByText("★5.0 ・ 自分 ★5 ・ 他の人 0件")).toBeVisible()
    await page.reload()
    await expect(page.getByText("★5.0 ・ 自分 ★5 ・ 他の人 0件")).toBeVisible()
    await shot(page, "project-detail/trials-rated")
  })

  await test.step("星0に変えても、未レビューとは別の表示になる", async () => {
    await page.getByText("加水率65%", { exact: true }).click()
    await page.getByRole("radio", { name: "星0" }).click()
    await expect(page.getByRole("radio", { name: "星0" })).toBeChecked()
    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page.getByText("★0.0 ・ 自分 ★0 ・ 他の人 0件")).toBeVisible()
  })
})
