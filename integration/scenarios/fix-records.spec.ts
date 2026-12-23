import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { signIn } from "../support/auth.ts"
import { resetDb } from "../support/db.ts"
import { createProject, seedTrial } from "../support/seed.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(async ({ page }) => {
  resetDb()
  await signIn(page)
})

test("記録を直す: 記録中の試行の内容を書き換える", async ({ page, request }) => {
  setServerTime("2026-12-10T09:00:00+09:00")
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await seedTrial(request, projectId, {
    name: "加水率68%",
    memo: "前回より生地を柔らかくする",
    day: "2026-12-09",
  })

  const dialog = page.getByRole("dialog")
  const current = page.locator('li[aria-current="step"]')

  await page.goto(`/projects/${projectId}/trials/${trialId}`)
  await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()

  await test.step("試行名とメモを直す", async () => {
    await page.getByRole("button", { name: "編集", exact: true }).click()
    // 試行名の長さは backend だけが検証する
    await page.getByLabel("試行名").fill("加水率68%".repeat(17))
    await page.getByRole("button", { name: "保存" }).click()
    await expect(page.getByRole("alert")).toHaveText("Trial名は100文字以内で入力してください")
    await shot(page, "trial-detail/edit-trial-error")

    await page.getByLabel("試行名").fill("加水率68% 低温長時間")
    await page.getByLabel("メモ").fill("前回より生地を柔らかくする。打ち粉は少なめ")
    await shot(page, "trial-detail/edit-trial")
    await page.getByRole("button", { name: "保存" }).click()
    await expect(page.getByRole("heading", { name: "加水率68% 低温長時間" })).toBeVisible()
    await shot(page, "trial-detail/edit-trial-saved")
  })

  await test.step("工程名を直す", async () => {
    await current.getByRole("button", { name: "工程を編集" }).click()
    await dialog.getByLabel("工程名").fill("一次発酵（冷蔵 24 時間）")
    await shot(page, "trial-detail/step-edit-modal")
    await dialog.getByRole("button", { name: "保存" }).click()
    await expect(dialog).toBeHidden()
    await expect(current).toContainText("一次発酵（冷蔵 24 時間）")
  })

  await test.step("パラメーターを直す", async () => {
    await current.getByRole("button", { name: "低温発酵 を編集" }).click()
    await expect(dialog).toContainText("変更できません")
    await dialog.getByLabel("時間", { exact: true }).fill("48")
    await shot(page, "trial-detail/parameter-edit")
    await dialog.getByRole("button", { name: "保存" }).click()
    await expect(dialog).toBeHidden()
    await expect(current.getByText("48時間")).toBeVisible()
  })

  await test.step("パラメーターを削除する", async () => {
    await current.getByRole("button", { name: "発酵場所 を削除" }).click()
    await expect(current.getByText("削除しますか？")).toBeVisible()
    await shot(page, "trial-detail/parameter-delete-confirm")
    await current.getByRole("button", { name: "削除", exact: true }).click()
    await expect(current.getByText("冷蔵庫")).toHaveCount(0)
    await shot(page, "trial-detail/records-fixed")
  })

  await test.step("開き直しても直した内容が残る", async () => {
    await page.reload()
    await expect(page.getByRole("heading", { name: "加水率68% 低温長時間" })).toBeVisible()
    await expect(current).toContainText("一次発酵（冷蔵 24 時間）")
    await expect(current.getByText("48時間")).toBeVisible()
    await expect(current.getByText("冷蔵庫")).toHaveCount(0)

    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page.getByText("加水率68% 低温長時間", { exact: true })).toBeVisible()
  })
})
