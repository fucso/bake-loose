import { execFileSync } from "node:child_process"

import { DATABASE_URL } from "./env.ts"

export const resetDb = () => {
  execFileSync(
    "psql",
    [
      DATABASE_URL,
      "-q",
      "-v",
      "ON_ERROR_STOP=1",
      "-c",
      "TRUNCATE users, projects, trials, steps, parameters RESTART IDENTITY CASCADE",
    ],
    { stdio: "pipe" },
  )
}
