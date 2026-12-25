import { expect, test, type Locator, type Page } from "@playwright/test"

import { setServerTime } from "../support/clock.ts"
import { signIn } from "../support/auth.ts"
import { resetDb } from "../support/db.ts"
import { readJpeg, withGpsExif } from "../support/jpeg.ts"
import { shot } from "../support/shot.ts"

test.beforeEach(async ({ page }) => {
  resetDb()
  await signIn(page)
})

// 大きなバイナリをリポジトリに置かないため、画像はブラウザの canvas で作る
const drawJpeg = async (page: Page, width: number, height: number, color: string) => {
  const base64 = await page.evaluate(
    ({ width, height, color }) => {
      const canvas = document.createElement("canvas")
      canvas.width = width
      canvas.height = height
      const context = canvas.getContext("2d")!
      context.fillStyle = color
      context.fillRect(0, 0, width, height)
      context.fillStyle = "#fef3c7"
      context.beginPath()
      context.arc(width / 2, height / 2, Math.min(width, height) / 3, 0, Math.PI * 2)
      context.fill()
      return canvas.toDataURL("image/jpeg", 0.95).split(",")[1]
    },
    { width, height, color },
  )
  return Buffer.from(base64, "base64")
}

const jpegFile = (name: string, buffer: Buffer) => ({ name, mimeType: "image/jpeg", buffer })

// 画像ごとに幅を変えておき、表示されている幅の並びで追加順を確かめる
const expectPhotos = async (gallery: Locator, widths: number[]) => {
  const images = gallery.getByRole("img")
  await expect(images).toHaveCount(widths.length)
  // 画面外の画像は読み込みを遅らせるため、表示位置まで送る
  for (const image of await images.all()) await image.scrollIntoViewIfNeeded()
  await expect
    .poll(() => images.evaluateAll((all) => (all as HTMLImageElement[]).map((img) => (img.complete ? img.naturalWidth : 0))))
    .toEqual(widths)
}

test("写真を残す: 試行と工程に写真を付け、完了した後も見返して整理する", async ({ page }) => {
  const dialog = page.getByRole("dialog")
  const trialPhotos = page.getByRole("region", { name: "完成の写真" })
  const firstStep = page.getByRole("listitem").filter({ hasText: "一次発酵" })
  const stepPhotos = firstStep.getByRole("region", { name: "工程の写真" })
  const current = page.locator('li[aria-current="step"]')

  const addPhotos = async (gallery: Locator, ...files: ReturnType<typeof jpegFile>[]) => {
    await gallery.getByLabel("選んだ画像").setInputFiles(files)
  }
  const photo = async (width: number, color: string) => jpegFile(`photo-${width}.jpg`, await drawJpeg(page, width, 300, color))
  const scrollToTop = () => page.evaluate(() => window.scrollTo(0, 0))

  setServerTime("2026-12-12T10:00:00+09:00")

  await test.step("試行と工程を用意する", async () => {
    await page.goto("/")
    await page.getByRole("button", { name: "+ 新規作成" }).first().click()
    await page.getByLabel("プロジェクト名").fill("カンパーニュ")
    await page.getByRole("button", { name: "作成", exact: true }).click()
    await expect(dialog).toBeHidden()

    await page.getByRole("link", { name: "カンパーニュ" }).click()
    await page.getByRole("button", { name: "最初の試行を記録する" }).click()
    await page.getByLabel("試行名（任意）").fill("全粒粉20%")
    await page.getByRole("button", { name: "作成", exact: true }).click()
    await expect(dialog).toBeHidden()

    await page.getByText("全粒粉20%", { exact: true }).click()
    for (const name of ["一次発酵", "焼成"]) {
      await page.getByRole("button", { name: "+ 工程を追加" }).click()
      await dialog.getByLabel("工程名").fill(name)
      await dialog.getByRole("button", { name: "追加" }).click()
      await expect(dialog).toBeHidden()
    }
    await expect(firstStep).toBeVisible()
  })

  await test.step("完成形の写真を付ける", async () => {
    // 撮影方向 6（右に 90 度回して表示する）の 4032×3024。縮小後は縦長の 1536×2048 になる
    const original = withGpsExif(await drawJpeg(page, 4032, 3024, "#92400e"), 6)
    expect(readJpeg(original).app1.join()).toContain("Exif")

    await addPhotos(trialPhotos, jpegFile("camera.jpg", original), await photo(400, "#1d4ed8"))
    await expectPhotos(trialPhotos, [1536, 400])

    const url = await trialPhotos.getByRole("img", { name: "画像 1" }).getAttribute("src")
    const response = await page.request.get(url!)
    expect(response.ok()).toBe(true)
    // APP1 が無ければ、EXIF も XMP も残っておらず、位置情報を持たない
    expect(readJpeg(await response.body())).toEqual({ width: 1536, height: 2048, app1: [] })

    await scrollToTop()
    await shot(page, "trial-detail/trial-photos")
  })

  await test.step("工程の写真を付けて、拡大して見る", async () => {
    await addPhotos(stepPhotos, await photo(500, "#15803d"), await photo(600, "#7e22ce"))
    await expectPhotos(stepPhotos, [500, 600])
    await stepPhotos.scrollIntoViewIfNeeded()
    await shot(page, "trial-detail/step-photos")

    await stepPhotos.getByRole("button", { name: "画像 1" }).click()
    await expect(dialog.getByRole("img")).toBeVisible()
    await expect.poll(() => dialog.getByRole("img").evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(500)
    await shot(page, "trial-detail/photo-viewer")
    await dialog.getByRole("button", { name: "閉じる" }).click()
    await expect(dialog).toBeHidden()
  })

  await test.step("試行を完了した後にも写真を足す", async () => {
    setServerTime("2026-12-12T18:00:00+09:00")
    await current.getByRole("button", { name: "工程を完了にする" }).click()
    await expect(current).toContainText("焼成")
    await current.getByRole("button", { name: "工程を完了にする" }).click()
    await page.getByRole("button", { name: "完了にする", exact: true }).click()
    await expect(page.getByText(/完了日時/)).toBeVisible()

    // 工程の完了と写真の追加の後も、開いていた工程カードは開いたまま
    await addPhotos(stepPhotos, await photo(700, "#be123c"))
    await expectPhotos(stepPhotos, [500, 600, 700])
    await addPhotos(trialPhotos, await photo(800, "#0f766e"))
    await expectPhotos(trialPhotos, [1536, 400, 800])
    await scrollToTop()
    await shot(page, "trial-detail/photos-added-after-completion")
  })

  await test.step("開き直しても、追加した順に残っている", async () => {
    await page.reload()
    await expectPhotos(trialPhotos, [1536, 400, 800])
    await firstStep.getByRole("button", { name: /一次発酵/ }).click()
    await expectPhotos(stepPhotos, [500, 600, 700])
    await stepPhotos.scrollIntoViewIfNeeded()
    await shot(page, "trial-detail/photos-reloaded")
  })

  await test.step("写真を 1 枚削除する", async () => {
    await trialPhotos.getByRole("button", { name: "画像 2" }).click()
    await dialog.getByRole("button", { name: "削除", exact: true }).click()
    await expect(dialog.getByText("この画像を削除しますか？")).toBeVisible()
    await shot(page, "trial-detail/photo-delete-confirm")
    await dialog.getByRole("button", { name: "削除する" }).click()
    await expect(dialog).toBeHidden()
    await expectPhotos(trialPhotos, [1536, 800])

    await page.reload()
    await expectPhotos(trialPhotos, [1536, 800])
    await scrollToTop()
    await shot(page, "trial-detail/photo-deleted")
  })
})
