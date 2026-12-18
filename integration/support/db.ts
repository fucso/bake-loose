import { execFileSync } from "node:child_process"

import { DATABASE_URL } from "./env.ts"

/** シナリオ開始前に全テーブルを空にする。マイグレーション管理テーブルは残す */
export const resetDb = () => {
  execFileSync(
    "psql",
    [
      DATABASE_URL,
      "-q",
      "-v",
      "ON_ERROR_STOP=1",
      "-c",
      "TRUNCATE projects, trials, steps, parameters RESTART IDENTITY CASCADE",
    ],
    { stdio: "pipe" },
  )
}
