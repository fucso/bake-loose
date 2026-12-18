import { defineConfig } from "@playwright/test"

// PWA はモバイルファーストのため、スマートフォン相当の幅で撮る
const viewport = { width: 390, height: 844 }

export default defineConfig({
  testDir: "scenarios",
  outputDir: "test-results",
  // シナリオ間で DB を共有するため、直列で実行する
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  reporter: [["list"]],
  use: {
    baseURL: process.env.BASE_URL ?? "http://localhost:3000",
    viewport,
    deviceScaleFactor: 1,
    // 時刻表示とフォント選択が実行環境に依存しないよう固定する
    locale: "ja-JP",
    timezoneId: "Asia/Tokyo",
    colorScheme: "light",
    reducedMotion: "reduce",
    // dev サーバーの PWA 用 Service Worker がキャッシュ経由で描画を変えないようにする
    serviceWorkers: "block",
    trace: "off",
    launchOptions: {
      // 角丸の端のアンチエイリアスが回ごとに 1〜2 階調ずれるのを防ぐ。ラスタライズを単一スレッドに固定する
      args: [
        "--disable-partial-raster",
        "--num-raster-threads=1",
        "--disable-lcd-text",
        "--force-color-profile=srgb",
      ],
    },
  },
})
