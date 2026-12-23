// base と head のスクショをショット名で照合し、PR artifact に載せる Markdown レポートと添付画像を出力する。
// 使い方: node --experimental-strip-types scripts/compare.ts <base-dir> <head-dir> <out-dir> <base-sha> <head-sha>
// base-dir が無いときは base を撮影できなかったものとして扱い、比較せずに head のショットだけを載せる。
// 見た目の差分では失敗しない。head のショットが無いなど、レポートを作れないときだけ非ゼロで終了する。
import { execFileSync } from "node:child_process"
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import pixelmatch from "pixelmatch"
import { PNG } from "pngjs"

type Status = "changed" | "added" | "removed" | "unchanged" | "uncompared"
type Shot = { name: string; status: Status; note: string; image: Buffer }
type Scenario = { id: string; title: string; names: string[] }

// gh pr-artifact が 1 回の publish で受け付ける --attach の上限
const MAX_ATTACHMENTS = 50
const GAP = 16
const GIF_SECONDS_PER_SHOT = 1.5

const listShots = (dir: string): string[] =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(".png"))
    .map((e) => join(e.parentPath, e.name).slice(dir.length + 1).replace(/\.png$/, ""))
    .sort()

const padTo = (png: PNG, width: number, height: number): PNG => {
  if (png.width === width && png.height === height) return png
  const out = new PNG({ width, height })
  PNG.bitblt(png, out, 0, 0, png.width, png.height, 0, 0)
  return out
}

const sideBySide = (images: PNG[]): Buffer => {
  const width = images.reduce((sum, p) => sum + p.width, GAP * (images.length - 1))
  const out = new PNG({ width, height: Math.max(...images.map((p) => p.height)) })
  let x = 0
  for (const p of images) {
    PNG.bitblt(p, out, 0, 0, p.width, p.height, x, 0)
    x += p.width + GAP
  }
  return PNG.sync.write(out)
}

// 画素が 1 つでも違えば changed。サイズが違うときは大きいほうに合わせた透明な余白を差分として数える
const compareShot = (name: string, before: Buffer, after: Buffer): Shot => {
  const unchanged: Shot = { name, status: "unchanged", note: "", image: after }
  if (before.equals(after)) return unchanged
  const a = PNG.sync.read(before)
  const b = PNG.sync.read(after)
  const width = Math.max(a.width, b.width)
  const height = Math.max(a.height, b.height)
  const diff = new PNG({ width, height })
  const diffPixels = pixelmatch(padTo(a, width, height).data, padTo(b, width, height).data, diff.data, width, height, {
    threshold: 0,
    includeAA: true,
  })
  const sizeChanged = a.width !== b.width || a.height !== b.height
  if (diffPixels === 0 && !sizeChanged) return unchanged
  const note = `${diffPixels} px${sizeChanged ? "、サイズ変更あり" : ""}`
  return { name, status: "changed", note, image: sideBySide([a, b, diff]) }
}

const collectShots = (baseDir: string, headDir: string): Shot[] => {
  const read = (dir: string, name: string) => readFileSync(join(dir, `${name}.png`))
  const head = listShots(headDir)
  if (!existsSync(baseDir)) {
    return head.map((name) => ({ name, status: "uncompared", note: "", image: read(headDir, name) }))
  }
  const base = listShots(baseDir)
  return [
    ...head.map((name): Shot =>
      base.includes(name)
        ? compareShot(name, read(baseDir, name), read(headDir, name))
        : { name, status: "added", note: "", image: read(headDir, name) },
    ),
    ...base
      .filter((name) => !head.includes(name))
      .map((name): Shot => ({ name, status: "removed", note: "", image: read(baseDir, name) })),
  ]
}

// shots.jsonl は support/shot.ts が撮影順に書き出す
const readScenarios = (headDir: string): Scenario[] => {
  const scenarios = new Map<string, Scenario>()
  for (const line of readFileSync(join(headDir, "shots.jsonl"), "utf8").trim().split("\n")) {
    const { scenario: id, title, name } = JSON.parse(line) as { scenario: string; title: string; name: string }
    const scenario = scenarios.get(id) ?? { id, title, names: [] }
    scenario.names.push(name)
    scenarios.set(id, scenario)
  }
  return [...scenarios.values()]
}

const writeGif = (headDir: string, names: string[], file: string) => {
  mkdirSync(dirname(file), { recursive: true })
  const input = Buffer.concat(names.map((name) => readFileSync(join(headDir, `${name}.png`))))
  const args = ["-loglevel", "error", "-y", "-f", "image2pipe", "-framerate", String(1 / GIF_SECONDS_PER_SHOT), "-c:v", "png", "-i", "-"]
  const filter = "split[a][b];[a]palettegen[p];[b][p]paletteuse"
  execFileSync("ffmpeg", [...args, "-vf", filter, file], { input, stdio: ["pipe", "inherit", "inherit"] })
}

const main = () => {
  const [baseDir, headDir, outDir, baseSha, headSha] = process.argv.slice(2)
  if (!baseDir || !headDir || !outDir || !baseSha || !headSha) {
    console.error("usage: compare.ts <base-dir> <head-dir> <out-dir> <base-sha> <head-sha>")
    process.exit(2)
  }
  if (!existsSync(headDir) || listShots(headDir).length === 0) {
    console.error(`head のスクショがありません: ${headDir}`)
    process.exit(1)
  }

  const shots = collectShots(baseDir, headDir)
  const compared = existsSync(baseDir)
  const of = (status: Status) => shots.filter((s) => s.status === status)
  const changed = of("changed")
  const added = of("added")
  const removed = of("removed")

  const scenarios = readScenarios(headDir)
  const gifPath = (s: Scenario) => `gifs/${s.id}.gif`

  // 上限を超えるときは、GIF と差分のあるショットの画像を優先して残す
  const attached = [...changed, ...added, ...removed, ...of("unchanged"), ...of("uncompared")].slice(
    0,
    MAX_ATTACHMENTS - scenarios.length,
  )
  const imagePath = (s: Shot) => `images/${s.name}.png`

  const renderShot = (s: Shot) => {
    const note = s.note && `（${s.note}）`
    const image = attached.includes(s)
      ? `![${s.name}](${imagePath(s)})`
      : `画像は添付の上限（${MAX_ATTACHMENTS} 件）を超えたため省略した。`
    return `#### ${s.name}${note}\n\n${image}`
  }
  const section = (title: string, list: Shot[]) =>
    list.length === 0 ? [] : [`### ${title}（${list.length}）`, ...list.map(renderShot)]

  const { GITHUB_SERVER_URL = "https://github.com", GITHUB_REPOSITORY = "", GITHUB_STEP_SUMMARY } = process.env
  const commit = (sha: string) => `[\`${sha.slice(0, 7)}\`](${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/commit/${sha})`
  const timestamp = new Date().toLocaleString("sv-SE", { timeZone: "Asia/Tokyo" })
  const result = compared
    ? `変化あり ${changed.length} / 追加 ${added.length} / 削除 ${removed.length} / 変化なし ${of("unchanged").length}`
    : "base の撮影に失敗したため、比較していない"

  const overview = [
    "## スクショ差分",
    [
      `- 比較コミット: ${commit(baseSha)}（merge-base）→ ${commit(headSha)}（head）`,
      `- 作成日時: ${timestamp} JST`,
      `- 結果: ${result}`,
    ].join("\n"),
  ]
  const hasDiff = changed.length + added.length + removed.length > 0
  const all = shots.filter((s) => s.status !== "removed")
  const report = [
    ...overview,
    ...section("変化あり: 左から before / after / diff", changed),
    ...section("追加", added),
    ...section("削除", removed),
    ...(compared && !hasDiff ? ["差分のあるスクショは無い。"] : []),
    `### シナリオごとの流れ（${scenarios.length}）`,
    ...scenarios.map((s) => `#### ${s.title}（${s.names.length} 枚）\n\n![${s.id}](${gifPath(s)})`),
    `<details>\n<summary>すべてのスクショ（${all.length}）</summary>`,
    ...all.map(renderShot),
    "</details>",
  ]

  rmSync(outDir, { recursive: true, force: true })
  mkdirSync(outDir, { recursive: true })
  for (const s of attached) {
    const file = join(outDir, imagePath(s))
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, s.image)
  }
  for (const s of scenarios) writeGif(headDir, s.names, join(outDir, gifPath(s)))
  writeFileSync(join(outDir, "report.md"), `${report.join("\n\n")}\n`)
  writeFileSync(join(outDir, "attachments.txt"), [...scenarios.map(gifPath), ...attached.map(imagePath)].map((path) => `${path}\n`).join(""))

  const summary = `${overview.join("\n\n")}\n\n画像は PR の Artifacts タブの \`screenshot-report\` にある。\n`
  console.log(summary)
  if (GITHUB_STEP_SUMMARY) appendFileSync(GITHUB_STEP_SUMMARY, summary)
  if (hasDiff) {
    console.log(`::notice title=スクショに差分があります::${result}。PR の Artifacts タブの screenshot-report で確認できます`)
  }
}

main()
