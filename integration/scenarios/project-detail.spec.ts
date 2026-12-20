import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { resetDb } from "../support/db.ts"
import { completeTrial, createProject, createTrial } from "../support/seed.ts"
import { abortOperation, holdOperation, rejectOperation } from "../support/graphql.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(() => resetDb())

const START = "2026-01-10T09:00:00+09:00"

test("プロジェクト詳細: Trial が無い状態から作成する", async ({ page, request }) => {
  setServerTime(START)
  const projectId = await createProject(request, "ナポリピッツァ")

  await page.goto(`/projects/${projectId}`)
  await expect(page.getByRole("button", { name: "最初の試行を記録する" })).toBeVisible()
  await shot(page, "project-detail/trials-empty")

  await page.getByRole("button", { name: "最初の試行を記録する" }).click()
  await expect(page.getByRole("dialog")).toBeVisible()
  await page.getByLabel("試行名（任意）").fill("加水率68% 24時間低温発酵")
  await shot(page, "project-detail/create-trial-sheet")

  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByText("加水率68% 24時間低温発酵")).toBeVisible()
  await expect(page.getByRole("dialog")).toBeHidden()
  await shot(page, "project-detail/trial-created")
})

test("プロジェクト詳細: Trial 一覧を表示する", async ({ page, request }) => {
  setServerTime(START)
  const projectId = await createProject(request, "ナポリピッツァ")
  const done = await createTrial(request, projectId, { name: "加水率65%" })
  setServerTime("2026-01-10T18:00:00+09:00")
  await completeTrial(request, done)
  await createTrial(request, projectId, { name: "加水率68%" })
  await createTrial(request, projectId, {})

  await page.goto(`/projects/${projectId}`)
  await expect(page.getByText("加水率65%")).toBeVisible()
  await shot(page, "project-detail/trials-list")
})

test("プロジェクト詳細: 名前もメモも空のまま Trial を作成する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")

  await page.goto(`/projects/${projectId}`)
  await page.getByRole("button", { name: "最初の試行を記録する" }).click()
  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByRole("dialog")).toBeHidden()
  await expect(page.getByText("名称未設定の試行")).toBeVisible()
  await shot(page, "project-detail/trial-created-unnamed")
})

test("プロジェクト詳細: 作成シートで名前とメモを入力する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  await createTrial(request, projectId, { name: "加水率65%" })

  await page.goto(`/projects/${projectId}`)
  await page.getByRole("button", { name: "+ 新しい試行" }).click()
  await page.getByLabel("試行名（任意）").fill("加水率68%")
  await page.getByLabel("メモ（任意）").fill("前回より生地を柔らかくする")
  await shot(page, "project-detail/create-trial-sheet-filled")

  await page.getByRole("button", { name: "キャンセル" }).click()
  await expect(page.getByRole("dialog")).toBeHidden()
  await expect(page.getByText("加水率68%")).toHaveCount(0)
  await shot(page, "project-detail/create-trial-cancelled")
})

test("プロジェクト詳細: Trial の作成に失敗するとシート内に表示する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  await rejectOperation(page, "CreateTrial", "試行名は100文字以内で入力してください")

  await page.goto(`/projects/${projectId}`)
  await page.getByRole("button", { name: "最初の試行を記録する" }).click()
  await page.getByLabel("試行名（任意）").fill("加水率68%")
  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByRole("dialog").getByText("試行名は100文字以内で入力してください")).toBeVisible()
  await shot(page, "project-detail/create-trial-error")
})

test("プロジェクト詳細: Trial 一覧を読み込み中に表示する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const release = await holdOperation(page, "TrialsByProject")

  await page.goto(`/projects/${projectId}`)
  await expect(page.getByText("読み込み中...")).toBeVisible()
  await shot(page, "project-detail/trials-loading")
  release()
  await expect(page.getByText("まだ試行がありません")).toBeVisible()
})

test("プロジェクト詳細: Trial 一覧の取得に失敗すると再試行できる", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  await createTrial(request, projectId, { name: "加水率68%" })
  await abortOperation(page, "TrialsByProject")

  await page.goto(`/projects/${projectId}`)
  await expect(page.getByText("試行の取得に失敗しました")).toBeVisible()
  await shot(page, "project-detail/trials-fetch-error")

  await page.unrouteAll({ behavior: "ignoreErrors" })
  await page.getByRole("button", { name: "再試行" }).click()
  await expect(page.getByText("加水率68%")).toBeVisible()
  await shot(page, "project-detail/trials-retried")
})

test("プロジェクト詳細: 存在しないプロジェクトは見つからない表示になる", async ({ page }) => {
  await page.goto("/projects/00000000-0000-0000-0000-000000000000")
  await expect(page.getByText("指定されたプロジェクトが見つかりません")).toBeVisible()
  await shot(page, "project-detail/not-found")
})

test("プロジェクト詳細: プロジェクトの取得に失敗すると再試行できる", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  await abortOperation(page, "Project")

  await page.goto(`/projects/${projectId}`)
  await expect(page.getByText("プロジェクトの取得に失敗しました")).toBeVisible()
  await shot(page, "project-detail/project-fetch-error")
})

test("プロジェクト詳細: 戻るで一覧へ、Trial を選ぶと詳細へ遷移する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  const trialId = await createTrial(request, projectId, { name: "加水率68%" })

  await page.goto(`/projects/${projectId}`)
  await page.getByText("加水率68%").click()
  await expect(page).toHaveURL(new RegExp(`/projects/${projectId}/trials/${trialId}$`))

  await page.goBack()
  await page.getByRole("link", { name: "← 戻る" }).click()
  await expect(page).toHaveURL(/\/projects$/)
  await expect(page.getByRole("link", { name: "ナポリピッツァ" })).toBeVisible()
})
