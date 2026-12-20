import { expect, test } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { resetDb } from "../support/db.ts"
import { createProject } from "../support/seed.ts"
import { abortOperation, holdOperation } from "../support/graphql.ts"
import { shot } from "../support/shot.ts"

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

test("プロジェクト一覧: 名前が空のまま作成するとエラーになる", async ({ page }) => {
  await page.goto("/")
  await page.getByRole("button", { name: "+ 新規作成" }).first().click()
  await expect(page.getByRole("dialog")).toBeVisible()
  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByText("プロジェクト名を入力してください")).toBeVisible()
  await shot(page, "projects/create-name-required")
})

test("プロジェクト一覧: 作成をやめると一覧に戻る", async ({ page, request }) => {
  await createProject(request, "ナポリピッツァ")
  await page.goto("/")
  await page.getByRole("button", { name: "+ 新規作成" }).click()
  await page.getByLabel("プロジェクト名").fill("作らない")
  await page.getByRole("button", { name: "キャンセル" }).click()
  await expect(page.getByRole("dialog")).toBeHidden()
  await expect(page.getByText("作らない")).toHaveCount(0)
  await shot(page, "projects/create-cancelled")
})

test("プロジェクト一覧: 読み込み中を表示する", async ({ page }) => {
  const release = await holdOperation(page, "Projects")
  await page.goto("/")
  await expect(page.getByText("読み込み中...")).toBeVisible()
  await shot(page, "projects/loading")
  release()
  await expect(page.getByText("まだプロジェクトがありません")).toBeVisible()
})

test("プロジェクト一覧: 取得に失敗すると再試行できる", async ({ page, request }) => {
  await createProject(request, "ナポリピッツァ")
  await abortOperation(page, "Projects")
  await page.goto("/")
  await expect(page.getByText("プロジェクトの取得に失敗しました")).toBeVisible()
  await shot(page, "projects/fetch-error")

  await page.unrouteAll({ behavior: "ignoreErrors" })
  await page.getByRole("button", { name: "再試行" }).click()
  await expect(page.getByRole("link", { name: "ナポリピッツァ" })).toBeVisible()
  await shot(page, "projects/retried")
})

test("プロジェクト一覧: プロジェクトを選ぶと詳細へ遷移する", async ({ page, request }) => {
  const projectId = await createProject(request, "ナポリピッツァ")
  await page.goto("/")
  await page.getByRole("link", { name: "ナポリピッツァ" }).click()
  await expect(page).toHaveURL(new RegExp(`/projects/${projectId}$`))
  await expect(page.getByRole("heading", { name: "ナポリピッツァ" })).toBeVisible()
})
