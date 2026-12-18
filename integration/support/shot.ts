import type { Locator, Page } from "@playwright/test"
import { mkdirSync } from "node:fs"
import { join } from "node:path"

import { SCREENSHOT_DIR } from "./env.ts"

/**
 * 画面を撮影する。
 *
 * name は "<画面>/<状態>" の形の固定名で、後続の比較で base と head を名前で突き合わせる鍵になる。
 * 撮影順や実行順に依存させない。
 * mask には、サーバーの現在時刻が表示される要素を渡す（シードで固定できない値）。
 */
export const shot = async (page: Page, name: string, options: { mask?: Locator[] } = {}) => {
  if (!/^[a-z0-9-]+\/[a-z0-9-]+$/.test(name)) {
    throw new Error(`ショット名は "<画面>/<状態>"（小文字英数とハイフン）で付けてください: ${name}`)
  }
  const file = join(SCREENSHOT_DIR, `${name}.png`)
  mkdirSync(join(SCREENSHOT_DIR, name.split("/")[0]), { recursive: true })
  // 直前の操作でポインターが要素の上に残ると、hover の色遷移の途中で撮れてしまう。画面外へ退避する
  await page.mouse.move(0, 0)
  await page.evaluate(() => document.fonts.ready)
  // 直前の操作による再描画（スクロール・ダイアログの表示など）が落ち着く前に撮ると、
  // 角丸の端のアンチエイリアスが回ごとにずれる。2 フレーム待ってから撮る
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  await page.screenshot({
    path: file,
    animations: "disabled",
    caret: "hide",
    scale: "css",
    // サーバー時刻が表示に出る箇所（UI から完了した直後の完了日時など）は固定色で塗りつぶす
    mask: options.mask,
    maskColor: "#ff00ff",
  })
}
