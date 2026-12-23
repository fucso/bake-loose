import { test, type Page } from "@playwright/test"
import { appendFileSync, mkdirSync } from "node:fs"
import { basename, join } from "node:path"

import { SCREENSHOT_DIR } from "./env.ts"

// name は base と head のスクショを突き合わせる鍵。撮影順や実行順に依存させない
export const shot = async (page: Page, name: string) => {
  if (!/^[a-z0-9-]+\/[a-z0-9-]+$/.test(name)) {
    throw new Error(`ショット名は "<画面>/<状態>"（小文字英数とハイフン）で付けてください: ${name}`)
  }
  const file = join(SCREENSHOT_DIR, `${name}.png`)
  mkdirSync(join(SCREENSHOT_DIR, name.split("/")[0]), { recursive: true })
  // 直前の操作でポインターが要素の上に残ると、hover の色遷移の途中で撮れてしまう。画面外へ退避する
  await page.mouse.move(0, 0)
  await page.evaluate(() => document.fonts.ready)
  // 再描画が落ち着く前に撮ると角丸の端のアンチエイリアスが回ごとにずれるため、2 フレーム待つ
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  await page.screenshot({
    path: file,
    animations: "disabled",
    caret: "hide",
    scale: "css",
  })
  const { file: specFile, title } = test.info()
  const entry = { scenario: basename(specFile, ".spec.ts"), title, name }
  appendFileSync(join(SCREENSHOT_DIR, "shots.jsonl"), `${JSON.stringify(entry)}\n`)
}
