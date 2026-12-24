import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { signIn } from "../support/auth.ts"
import { resetDb } from "../support/db.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(async ({ page }) => {
  resetDb()
  await signIn(page)
})

test("はじめての記録: プロジェクトを作り、試行を最初から最後まで記録する", async ({ page }) => {
  const dialog = page.getByRole("dialog")
  const current = page.locator('li[aria-current="step"]')
  const addStep = async (name: string, startedAt?: string) => {
    await page.getByRole("button", { name: "+ 工程を追加" }).click()
    await dialog.getByLabel("工程名").fill(name)
    if (startedAt) await dialog.getByLabel("開始日時").fill(startedAt)
  }
  const addQuantity = async (key: string, amount: string, unit: string) => {
    await current.getByRole("button", { name: "パラメーター追加" }).click()
    await dialog.getByText("項目と値", { exact: true }).click()
    await dialog.getByLabel("項目名").fill(key)
    await dialog.getByLabel("数量").fill(amount)
    await dialog.getByLabel("単位").fill(unit)
  }
  const save = async () => {
    await dialog.getByRole("button", { name: "保存" }).click()
    await expect(dialog).toBeHidden()
  }

  setServerTime("2026-12-10T09:00:00+09:00")

  await test.step("プロジェクトを登録する", async () => {
    await page.goto("/")
    await expect(page.getByText("まだプロジェクトがありません")).toBeVisible()
    await shot(page, "projects/empty")

    await page.getByRole("button", { name: "+ 新規作成" }).first().click()
    await page.getByLabel("プロジェクト名").fill("ナポリピッツァ")
    await shot(page, "projects/create-modal")

    await page.getByRole("button", { name: "作成", exact: true }).click()
    await expect(dialog).toBeHidden()
    await expect(page.getByRole("link", { name: "ナポリピッツァ" })).toBeVisible()
    await shot(page, "projects/created")
  })

  await test.step("試行を作る", async () => {
    await page.getByRole("link", { name: "ナポリピッツァ" }).click()
    await expect(page).toHaveURL(/\/projects\/[0-9a-f-]{36}$/)
    await expect(page.getByRole("button", { name: "最初の試行を記録する" })).toBeVisible()
    await shot(page, "project-detail/trials-empty")

    await page.getByRole("button", { name: "最初の試行を記録する" }).click()
    await page.getByLabel("試行名（任意）").fill("加水率68%")
    await page.getByLabel("メモ（任意）").fill("前回より生地を柔らかくする")
    await shot(page, "project-detail/create-trial-sheet")

    await page.getByRole("button", { name: "作成", exact: true }).click()
    await expect(dialog).toBeHidden()
    await expect(page.getByText("加水率68%", { exact: true })).toBeVisible()
    await shot(page, "project-detail/trial-created")
  })

  await test.step("工程を記録する", async () => {
    await page.getByText("加水率68%", { exact: true }).click()
    await expect(page).toHaveURL(/\/projects\/[0-9a-f-]{36}\/trials\/[0-9a-f-]{36}$/)
    await expect(page.getByText("まだ工程が記録されていません")).toBeVisible()
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toHaveCount(1)
    await shot(page, "trial-detail/steps-empty")

    await addStep("計量・ミキシング", "2026-12-10T09:00")
    await shot(page, "trial-detail/step-add-modal")
    await dialog.getByRole("button", { name: "追加" }).click()
    await expect(dialog).toBeHidden()

    await addStep("一次発酵")
    await dialog.getByRole("button", { name: "追加" }).click()
    await expect(dialog).toBeHidden()
    await expect(page.getByText("一次発酵")).toBeVisible()
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toHaveCount(1)
    await shot(page, "trial-detail/step-timeline")
  })

  await test.step("パラメーターを記録する", async () => {
    await addQuantity("強力粉", "300", "g")
    await shot(page, "trial-detail/parameter-add-sheet")
    await save()
    await addQuantity("水", "204", "g")
    await save()
    await expect(current.getByText("204g")).toBeVisible()
    await shot(page, "trial-detail/parameters-recorded")
  })

  await test.step("工程を完了して、次の工程を記録する", async () => {
    setServerTime("2026-12-10T09:30:00+09:00")
    await current.getByRole("button", { name: "工程を完了にする" }).click()
    await expect(current).toContainText("一次発酵")

    await current.getByRole("button", { name: "パラメーター追加" }).click()
    await dialog.getByText("経過時間", { exact: true }).click()
    await dialog.getByLabel("内容").fill("低温発酵")
    await dialog.getByLabel("時間", { exact: true }).fill("24")
    await dialog.getByLabel("単位").selectOption({ label: "時間" })
    await save()
    await expect(current.getByText("低温発酵")).toBeVisible()
    await shot(page, "trial-detail/step-completed")
  })

  await test.step("試行を完了する", async () => {
    await expect(page.getByRole("button", { name: "完了にする", exact: true })).toHaveCount(0)
    setServerTime("2026-12-11T18:00:00+09:00")
    await current.getByRole("button", { name: "工程を完了にする" }).click()
    await page.getByRole("button", { name: "完了にする", exact: true }).click()
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toHaveCount(0)
    await page.evaluate(() => window.scrollTo(0, 0))
    await shot(page, "trial-detail/trial-completed")

    // 記録が保存されていて、開き直すと完了済みの俯瞰表示になる
    await page.reload()
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await shot(page, "trial-detail/trial-completed-reloaded")
  })

  await test.step("プロジェクトの試行一覧へ戻る", async () => {
    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page).toHaveURL(/\/projects\/[0-9a-f-]{36}$/)
    await expect(page.getByText("加水率68%", { exact: true })).toBeVisible()
    await shot(page, "project-detail/trial-completed")
  })
})
