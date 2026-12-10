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
  use: {
    baseURL: process.env.BASE_URL,
    viewport,
    deviceScaleFactor: 2,
    video: { mode: "on", size: viewport },
    trace: "off",
  },
})
