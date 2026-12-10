// node --test .claude/skills/pr-screencast/scripts/update-pr.test.mjs
import { test } from "node:test"
import assert from "node:assert/strict"
import { END, START, parseShots, renderVisuals, replaceSection } from "./update-pr.mjs"

test("マーカーが無ければ既存の説明文の末尾にセクションを追加する", () => {
  assert.equal(replaceSection("## Summary\n本文\n", "v1"), `## Summary\n本文\n\n${START}\nv1\n${END}`)
})

test("説明文が空ならセクションだけになる", () => {
  assert.equal(replaceSection(null, "v1"), `${START}\nv1\n${END}`)
})

test("再撮影するとセクションだけが差し替わり、前後の本文は残る", () => {
  const first = replaceSection("前\n", "v1") + "\n\n後"
  const second = replaceSection(first, "v2")
  assert.equal(second, `前\n\n${START}\nv2\n${END}\n\n後`)
  assert.equal(second.split(START).length, 2)
})

test("スクショは 3 枚ごとに表を分け、GIF を先頭に置く", () => {
  const shots = parseShots(
    ["a", "b", "c", "d"].map((f) => JSON.stringify({ file: `${f}.png`, caption: f })).join("\n") + "\n",
  )
  const md = renderVisuals("https://x", shots)
  assert.ok(md.startsWith('<img src="https://x/demo.gif"'))
  assert.equal(md.match(/^\| a \| b \| c \|$/gm)?.length, 1)
  assert.equal(md.match(/^\| d \|$/gm)?.length, 1)
})
