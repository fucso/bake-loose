// PR ごとに書き換えるシナリオ。PR #86（Trial 一覧と作成シート）を撮った例を雛形にしている。
// テストは 1 つだけにする（録画が 1 本になるように）。
import { expect, test } from "@playwright/test"
import { gql, pause, shot } from "./helpers.ts"

test("screencast", async ({ page, request }) => {
  // 前提データ: record.sh が実行のたびに DB を空にするので、名前の重複は気にしなくてよい
  const { createProject } = await gql<{ createProject: { id: string } }>(
    request,
    `mutation($input: CreateProjectInput!) { createProject(input: $input) { id } }`,
    { input: { name: "ナポリピッツァ" } },
  )

  // 1. 変更前の状態
  await page.goto(`/projects/${createProject.id}`)
  await expect(page.getByRole("button", { name: "最初の試行を記録する" })).toBeVisible()
  await pause(page, 800)
  await shot(page, "01-empty", "初期状態（0 件）")

  // 2. ユーザー操作。文字は pressSequentially で 1 文字ずつ入力すると録画で追いやすい
  await page.getByRole("button", { name: "最初の試行を記録する" }).click()
  await expect(page.getByRole("dialog")).toBeVisible()
  await page.getByLabel("試行名（任意）").pressSequentially("加水率68% 24時間低温発酵", { delay: 60 })
  await pause(page)
  await shot(page, "02-sheet", "作成シート")

  // 3. 結果
  await page.getByRole("button", { name: "作成", exact: true }).click()
  await expect(page.getByText("加水率68% 24時間低温発酵")).toBeVisible()
  await pause(page, 1000)
  await shot(page, "03-list", "作成後の一覧")
})
