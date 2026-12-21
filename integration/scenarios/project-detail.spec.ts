import { setServerTime } from "../support/clock.ts"
import { resetDb } from "../support/db.ts"
import { completeTrial, createProject, createTrial } from "../support/seed.ts"
import { shot } from "../support/shot.ts"
import { expect, test } from "../support/test.ts"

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
