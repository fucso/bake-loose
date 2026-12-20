import { mkdirSync, writeFileSync } from "node:fs"
import { dirname } from "node:path"

import { FAKETIME_FILE } from "./env.ts"

// backend の時刻を固定する。時間経過を扱うシナリオは、この関数で明示的に時刻を進める
export const setServerTime = (iso: string) => {
  const at = new Date(iso)
  if (Number.isNaN(at.getTime())) throw new Error(`不正な日時です: ${iso}`)
  // libfaketime は backend コンテナのローカル時刻（UTC）で読む。日時のみの指定は固定になる
  const text = at.toISOString().slice(0, 19).replace("T", " ")
  mkdirSync(dirname(FAKETIME_FILE), { recursive: true })
  writeFileSync(FAKETIME_FILE, `${text}\n`)
}
