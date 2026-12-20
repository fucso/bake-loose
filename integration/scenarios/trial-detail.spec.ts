import { expect, test, type Page } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { resetDb } from "../support/db.ts"
import { abortOperation, holdOperation } from "../support/graphql.ts"
import {
  addParameter,
  addStep,
  completeStep,
  completeTrial,
  createProject,
  createTrial,
} from "../support/seed.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(() => {
  resetDb()
  setServerTime("2026-12-10T09:00:00+09:00")
})

const dialog = (page: Page) => page.getByRole("dialog")
const current = (page: Page) => page.locator('li[aria-current="step"]')
/** UI から完了した直後に表示される、サーバー時刻の日時 */
const completionTimes = (page: Page) => [page.getByText(/完了日時/), page.getByText(/ ・ 完了 /)]

const kv = (key: string, amount: number, unit: string) => ({
  type: "key_value",
  key,
  value: { type: "quantity", amount, unit },
})

/** 完了済み 1 件・記録中 1 件・未着手 1 件の工程を持つ記録中の Trial */
const seedWorkbench = async (request: Parameters<typeof createProject>[0]) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await createTrial(request, projectId, {
    name: "加水率68%",
    memo: "前回より生地を柔らかくする",
  })
  const mixing = await addStep(request, trialId, "計量・ミキシング", "2026-12-09T09:00:00+09:00")
  await addParameter(request, trialId, mixing, kv("強力粉", 300, "g"))
  await addParameter(request, trialId, mixing, kv("水", 204, "g"))
  await completeStep(request, trialId, mixing, "2026-12-09T09:30:00+09:00")
  const proofing = await addStep(request, trialId, "一次発酵", "2026-12-09T09:30:00+09:00")
  await addParameter(request, trialId, proofing, {
    type: "duration",
    duration: { value: 24, unit: "hour" },
    note: "低温発酵",
  })
  await addParameter(request, trialId, proofing, {
    type: "key_value",
    key: "発酵場所",
    value: { type: "text", value: "冷蔵庫" },
  })
  await addStep(request, trialId, "成形・焼成")
  return { projectId, trialId }
}

const openTrial = (page: Page, projectId: string, trialId: string) => page.goto(`/projects/${projectId}/trials/${trialId}`)

test.describe("Trial 詳細: 表示", () => {
  test("記録中の Trial は完了済みの工程を畳み、記録中の工程を強調する", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()
    await shot(page, "trial-detail/workbench")

    await page.getByRole("button", { name: /計量・ミキシング/ }).click()
    await expect(page.getByText("強力粉")).toBeVisible()
    await shot(page, "trial-detail/step-expanded")
  })

  test("名前もメモも無い Trial と、工程が 0 件の状態", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")
    const trialId = await createTrial(request, projectId)

    await openTrial(page, projectId, trialId)
    await expect(page.getByText("まだ工程が記録されていません")).toBeVisible()
    await shot(page, "trial-detail/steps-empty")
  })

  test("パラメーターが無い工程を表示する", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")
    const trialId = await createTrial(request, projectId, { name: "加水率68%" })
    await addStep(request, trialId, "計量・ミキシング", "2026-12-09T09:00:00+09:00")

    await openTrial(page, projectId, trialId)
    await expect(page.getByText("パラメーターは記録されていません")).toBeVisible()
    await shot(page, "trial-detail/step-without-parameters")
  })

  test("完了済みの Trial は全工程を畳んだ読み取り専用の俯瞰表示になる", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)
    await completeTrial(request, trialId, "2026-12-10T18:00:00+09:00")

    await openTrial(page, projectId, trialId)
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await expect(page.getByRole("button", { name: "完了にする", exact: true })).toHaveCount(0)
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toHaveCount(0)
    // 既知の不具合: 開始済みの工程が「未着手」と表示される。現状の表示のまま撮る
    await shot(page, "trial-detail/completed-overview")

    await page.getByRole("button", { name: /一次発酵/ }).click()
    await expect(page.getByText("低温発酵")).toBeVisible()
    await expect(page.getByRole("button", { name: "パラメーター追加" })).toHaveCount(0)
    await shot(page, "trial-detail/completed-step-expanded")
  })
})

test.describe("Trial 詳細: 見つからない・失敗", () => {
  test("存在しない Trial は見つからない表示になる", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")

    await openTrial(page, projectId, "00000000-0000-0000-0000-000000000000")
    await expect(page.getByText("指定された試行が見つかりません")).toBeVisible()
    await shot(page, "trial-detail/not-found")
  })

  test("UUID でない ID は見つからない表示になる", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")

    await openTrial(page, projectId, "not-a-uuid")
    await expect(page.getByText("指定された試行が見つかりません")).toBeVisible()
    await shot(page, "trial-detail/invalid-id")
  })

  test("読み込み中を表示する", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)
    const release = await holdOperation(page, "Trial")

    await openTrial(page, projectId, trialId)
    await expect(page.getByText("読み込み中...")).toBeVisible()
    await shot(page, "trial-detail/loading")
    release()
    await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()
  })

  test("取得に失敗すると再試行できる", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)
    await abortOperation(page, "Trial")

    await openTrial(page, projectId, trialId)
    await expect(page.getByText("試行の取得に失敗しました")).toBeVisible()
    await shot(page, "trial-detail/fetch-error")

    await page.unrouteAll({ behavior: "ignoreErrors" })
    await page.getByRole("button", { name: "再試行" }).click()
    await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()
  })

  test("戻るで所属プロジェクトの詳細へ戻る", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await page.getByRole("link", { name: "← 戻る" }).click()
    await expect(page).toHaveURL(new RegExp(`/projects/${projectId}$`))
    await expect(page.getByText("加水率68%")).toBeVisible()
  })
})

test.describe("Trial 詳細: Trial の操作", () => {
  test("名前とメモを編集する", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await page.getByRole("button", { name: "編集", exact: true }).click()
    await page.getByLabel("メモ").fill("前回より生地を柔らかくする。打ち粉は少なめ")
    await shot(page, "trial-detail/edit-trial")

    await page.getByRole("button", { name: "保存" }).click()
    await expect(page.getByText("打ち粉は少なめ")).toBeVisible()
    await shot(page, "trial-detail/edit-trial-saved")
  })

  test("編集をやめると元の表示に戻る", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await page.getByRole("button", { name: "編集", exact: true }).click()
    await page.getByLabel("試行名").fill("書き換えた名前")
    await page.getByRole("button", { name: "キャンセル" }).click()
    await expect(page.getByRole("heading", { name: "加水率68%" })).toBeVisible()
    await shot(page, "trial-detail/edit-trial-cancelled")
  })

  test("名前とメモを空にすると未設定に戻る", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await page.getByRole("button", { name: "編集", exact: true }).click()
    await page.getByLabel("試行名").fill("")
    await page.getByLabel("メモ").fill("")
    await page.getByRole("button", { name: "保存" }).click()
    await expect(page.getByRole("heading", { name: "名称未設定の試行" })).toBeVisible()
    await shot(page, "trial-detail/edit-trial-cleared")
  })

  test("Trial を完了する", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await page.getByRole("button", { name: /計量・ミキシング/ }).click()
    await page.getByRole("button", { name: "完了にする", exact: true }).click()
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await expect(page.getByRole("button", { name: "完了にする", exact: true })).toHaveCount(0)
    await page.evaluate(() => window.scrollTo(0, 0))
    await shot(page, "trial-detail/trial-completed", { mask: completionTimes(page) })

    await page.reload()
    await expect(page.getByText(/完了日時/)).toBeVisible()
    await shot(page, "trial-detail/trial-completed-reloaded", { mask: completionTimes(page) })
  })
})

test.describe("Trial 詳細: 工程の記録", () => {
  test("工程を追加・完了・編集する", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")
    const trialId = await createTrial(request, projectId, { name: "加水率68%" })
    await openTrial(page, projectId, trialId)
    await expect(page.getByText("まだ工程が記録されていません")).toBeVisible()
    await expect(page.getByRole("button", { name: "+ 工程を追加" })).toBeVisible()

    // 工程名が空のままでは追加できない
    await page.getByRole("button", { name: "+ 工程を追加" }).click()
    await dialog(page).getByRole("button", { name: "追加" }).click()
    await expect(dialog(page).getByText("工程名を入力してください")).toBeVisible()
    await shot(page, "trial-detail/step-add-name-required")

    await dialog(page).getByLabel("工程名").fill("計量・ミキシング")
    await dialog(page).getByLabel("開始日時").fill("2026-12-15T09:00")
    await shot(page, "trial-detail/step-add-modal")
    await dialog(page).getByRole("button", { name: "追加" }).click()
    await expect(dialog(page)).toBeHidden()

    await page.getByRole("button", { name: "+ 工程を追加" }).click()
    await dialog(page).getByLabel("工程名").fill("一次発酵")
    await dialog(page).getByRole("button", { name: "追加" }).click()
    await expect(dialog(page)).toBeHidden()
    await expect(page.getByText("一次発酵")).toBeVisible()
    await shot(page, "trial-detail/step-timeline")

    // 記録中の工程を完了すると、次の工程が記録中になる
    await current(page).getByRole("button", { name: "工程を完了にする" }).click()
    await expect(current(page)).toContainText("一次発酵")
    await shot(page, "trial-detail/step-completed", { mask: completionTimes(page) })

    await current(page).getByRole("button", { name: "工程を編集" }).click()
    await expect(dialog(page)).toBeVisible()
    await dialog(page).getByLabel("工程名").fill("一次発酵（冷蔵 24 時間）")
    await shot(page, "trial-detail/step-edit-modal")
    await dialog(page).getByRole("button", { name: "保存" }).click()
    await expect(current(page)).toContainText("一次発酵（冷蔵 24 時間）")
    await shot(page, "trial-detail/step-edited", { mask: completionTimes(page) })
  })

  test("工程の編集をやめる", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await current(page).getByRole("button", { name: "工程を編集" }).click()
    await dialog(page).getByLabel("工程名").fill("")
    await dialog(page).getByRole("button", { name: "保存" }).click()
    await expect(dialog(page).getByText("工程名を入力してください")).toBeVisible()
    await shot(page, "trial-detail/step-edit-name-required")

    await dialog(page).getByRole("button", { name: "キャンセル" }).click()
    await expect(dialog(page)).toBeHidden()
    await expect(current(page)).toContainText("一次発酵")
  })
})

test.describe("Trial 詳細: パラメーターの記録", () => {
  const sheet = (page: Page) => page.getByRole("dialog")
  const save = async (page: Page) => {
    await sheet(page).getByRole("button", { name: "保存" }).click()
    await expect(sheet(page)).toBeHidden()
  }
  const openAdd = async (page: Page, type: string) => {
    await current(page).getByRole("button", { name: "パラメーター追加" }).click()
    await expect(sheet(page)).toBeVisible()
    await sheet(page).getByText(type, { exact: true }).click()
  }

  test("4 種類のパラメーターを追加する", async ({ page, request }) => {
    const projectId = await createProject(request, "ナポリピッツァ")
    const trialId = await createTrial(request, projectId, { name: "加水率68%" })
    await addStep(request, trialId, "計量・ミキシング", "2026-12-15T09:00:00+09:00")

    await openTrial(page, projectId, trialId)
    await expect(page.getByText("パラメーターは記録されていません")).toBeVisible()
    await shot(page, "trial-detail/parameters-empty")

    await current(page).getByRole("button", { name: "パラメーター追加" }).click()
    await expect(sheet(page)).toBeVisible()
    await shot(page, "trial-detail/parameter-add-sheet")

    await sheet(page).getByText("項目と値", { exact: true }).click()
    await sheet(page).getByLabel("項目名").fill("強力粉")
    await sheet(page).getByLabel("数量").fill("300")
    await sheet(page).getByLabel("単位").fill("g")
    await shot(page, "trial-detail/parameter-add-quantity")
    await save(page)

    await openAdd(page, "項目と値")
    await sheet(page).getByLabel("項目名").fill("発酵場所")
    await sheet(page).getByText("文字列", { exact: true }).click()
    await sheet(page).getByLabel("値", { exact: true }).fill("冷蔵庫")
    await shot(page, "trial-detail/parameter-add-key-value-text")
    await save(page)

    await openAdd(page, "経過時間")
    await sheet(page).getByLabel("内容").fill("オートリーズ")
    await sheet(page).getByLabel("時間", { exact: true }).fill("30")
    await sheet(page).getByLabel("単位").selectOption({ label: "分" })
    await shot(page, "trial-detail/parameter-add-duration")
    await save(page)

    await openAdd(page, "時間マーカー")
    await sheet(page).getByLabel("内容").fill("折り返し")
    await sheet(page).getByLabel("経過時点").fill("2")
    await sheet(page).getByLabel("単位").selectOption({ label: "時間" })
    await shot(page, "trial-detail/parameter-add-time-marker")
    await save(page)

    await openAdd(page, "自由記述")
    await sheet(page).getByLabel("内容").fill("生地は少しべたつく")
    await shot(page, "trial-detail/parameter-add-text")
    await save(page)

    await expect(current(page).getByText("生地は少しべたつく")).toBeVisible()
    await shot(page, "trial-detail/parameters-all-types")
  })

  test("入力が不足していると保存できない", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await current(page).getByRole("button", { name: "パラメーター追加" }).click()
    await sheet(page).getByText("項目と値", { exact: true }).click()
    await sheet(page).getByRole("button", { name: "保存" }).click()
    await expect(sheet(page).getByText("項目名を入力してください")).toBeVisible()
    await shot(page, "trial-detail/parameter-key-required")

    await sheet(page).getByLabel("項目名").fill("塩")
    await sheet(page).getByLabel("数量").fill("0")
    await sheet(page).getByRole("button", { name: "保存" }).click()
    await expect(sheet(page).getByText("数量には0より大きい数値を入力してください")).toBeVisible()
    await shot(page, "trial-detail/parameter-amount-invalid")

    await sheet(page).getByText("経過時間", { exact: true }).click()
    await sheet(page).getByRole("button", { name: "保存" }).click()
    await expect(sheet(page).getByText("内容を入力してください")).toBeVisible()
    await shot(page, "trial-detail/parameter-note-required")

    await sheet(page).getByRole("button", { name: "キャンセル" }).click()
    await expect(sheet(page)).toBeHidden()
  })

  test("既存のパラメーターを編集する（種別は変更できない）", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await current(page).getByRole("button", { name: "低温発酵 を編集" }).click()
    await expect(sheet(page)).toContainText("変更できません")
    await sheet(page).getByLabel("時間", { exact: true }).fill("48")
    await shot(page, "trial-detail/parameter-edit")
    await save(page)
    await expect(current(page).getByText("48時間")).toBeVisible()
    await shot(page, "trial-detail/parameter-edited")
  })

  test("削除は同じ行で確認してから実行する", async ({ page, request }) => {
    const { projectId, trialId } = await seedWorkbench(request)

    await openTrial(page, projectId, trialId)
    await current(page).getByRole("button", { name: "発酵場所 を削除" }).click()
    await expect(current(page).getByText("削除しますか？")).toBeVisible()
    await shot(page, "trial-detail/parameter-delete-confirm")

    await current(page).getByRole("button", { name: "やめる" }).click()
    await expect(current(page).getByText("削除しますか？")).toHaveCount(0)
    await expect(current(page).getByText("冷蔵庫")).toBeVisible()
    await shot(page, "trial-detail/parameter-delete-cancelled")

    await current(page).getByRole("button", { name: "発酵場所 を削除" }).click()
    await current(page).getByRole("button", { name: "削除", exact: true }).click()
    await expect(current(page).getByText("冷蔵庫")).toHaveCount(0)
    await shot(page, "trial-detail/parameter-deleted")
  })
})
