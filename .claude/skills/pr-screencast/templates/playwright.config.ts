// prepare.sh が毎回上書きする。シナリオ側の調整は screencast.spec.ts で行う。
import { defineConfig } from "@playwright/test"

// PWA はモバイルファーストのため、スマートフォン相当の幅で撮る
const viewport = { width: 390, height: 844 }

export default defineConfig({
  testDir: ".",
  testMatch: "screencast.spec.ts",
  outputDir: "test-results",
  timeout: 120_000,
  workers: 1,
  // 要素が見つからないときに全体の時間切れ（120 秒）まで待たず、すぐ失敗させる
  expect: { timeout: 10_000 },
  use: {
    actionTimeout: 10_000,
    navigationTimeout: 30_000,
    baseURL: process.env.BASE_URL,
    viewport,
    deviceScaleFactor: 2,
    video: { mode: "on", size: viewport },
    trace: "off",
  },
})
