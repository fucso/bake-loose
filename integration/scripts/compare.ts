// base と head のスクショをショット名で照合し、差分レポートを出力する。
// 使い方: node --experimental-strip-types scripts/compare.ts <base-dir> <head-dir> <out-dir>
// 見た目の差分では失敗しない。ディレクトリが読めないなど、比較できないときだけ非ゼロで終了する。
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import pixelmatch from "pixelmatch"
import { PNG } from "pngjs"

type Changed = { name: string; diffPixels: number; sizeChanged: boolean }
type Result = { unchanged: string[]; changed: Changed[]; added: string[]; removed: string[] }

const listShots = (dir: string): string[] => {
  if (!existsSync(dir)) return []
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(".png"))
    .map((e) => join(e.parentPath, e.name).slice(dir.length + 1).replace(/\.png$/, ""))
    .sort()
}

const put = (file: string, data: Buffer) => {
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, data)
}

const padTo = (png: PNG, width: number, height: number): PNG => {
  if (png.width === width && png.height === height) return png
  const out = new PNG({ width, height })
  PNG.bitblt(png, out, 0, 0, png.width, png.height, 0, 0)
  return out
}

// 画素が 1 つでも違えば changed。サイズが違うときは大きいほうに合わせた透明な余白を差分として数える
const comparePng = (before: Buffer, after: Buffer) => {
  const a = PNG.sync.read(before)
  const b = PNG.sync.read(after)
  const width = Math.max(a.width, b.width)
  const height = Math.max(a.height, b.height)
  const pa = padTo(a, width, height)
  const pb = padTo(b, width, height)
  const diff = new PNG({ width, height })
  const diffPixels = pixelmatch(pa.data, pb.data, diff.data, width, height, { threshold: 0, includeAA: true })
  return { diffPixels, sizeChanged: a.width !== b.width || a.height !== b.height, diffImage: PNG.sync.write(diff) }
}

const compare = (baseDir: string, headDir: string, outDir: string): Result => {
  const base = new Set(listShots(baseDir))
  const head = new Set(listShots(headDir))
  const result: Result = { unchanged: [], changed: [], added: [], removed: [] }

  for (const name of [...head].sort()) {
    const headFile = join(headDir, `${name}.png`)
    if (!base.has(name)) {
      result.added.push(name)
      put(join(outDir, "added", `${name}.png`), readFileSync(headFile))
      continue
    }
    const before = readFileSync(join(baseDir, `${name}.png`))
    const after = readFileSync(headFile)
    if (before.equals(after)) {
      result.unchanged.push(name)
      continue
    }
    const { diffPixels, sizeChanged, diffImage } = comparePng(before, after)
    if (diffPixels === 0 && !sizeChanged) {
      result.unchanged.push(name)
      continue
    }
    result.changed.push({ name, diffPixels, sizeChanged })
    put(join(outDir, "changed", name, "before.png"), before)
    put(join(outDir, "changed", name, "after.png"), after)
    put(join(outDir, "changed", name, "diff.png"), diffImage)
  }
  for (const name of [...base].sort()) {
    if (head.has(name)) continue
    result.removed.push(name)
    put(join(outDir, "removed", `${name}.png`), readFileSync(join(baseDir, `${name}.png`)))
  }
  return result
}

const escapeHtml = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;")

const figure = (label: string, src: string) =>
  `<figure><figcaption>${label}</figcaption><a href="${escapeHtml(src)}"><img src="${escapeHtml(src)}" loading="lazy"></a></figure>`

const renderHtml = (r: Result): string => {
  const sections: string[] = []
  for (const c of r.changed) {
    const note = c.sizeChanged ? "サイズ変更あり" : ""
    sections.push(
      `<section><h3>${escapeHtml(c.name)} <small>${c.diffPixels} px ${note}</small></h3><div class="row">` +
        figure("before", `changed/${c.name}/before.png`) +
        figure("after", `changed/${c.name}/after.png`) +
        figure("diff", `changed/${c.name}/diff.png`) +
        `</div></section>`,
    )
  }
  const single = (title: string, dir: string, names: string[]) =>
    names.length === 0
      ? ""
      : `<h2>${title}（${names.length}）</h2>` +
        names
          .map((n) => `<section><h3>${escapeHtml(n)}</h3><div class="row">${figure(title, `${dir}/${n}.png`)}</div></section>`)
          .join("")
  return `<!doctype html>
<html lang="ja"><head><meta charset="utf-8"><title>スクショ差分</title>
<style>
body{font-family:system-ui,sans-serif;margin:16px;color:#222}
.row{display:flex;gap:12px;align-items:flex-start;flex-wrap:wrap}
figure{margin:0}figcaption{font-size:12px;color:#666}
img{width:240px;border:1px solid #ccc;background:#fff}
small{font-weight:normal;color:#666}
</style></head><body>
<h1>スクショ差分</h1>
<p>変化なし ${r.unchanged.length} / 変化あり ${r.changed.length} / 追加 ${r.added.length} / 削除 ${r.removed.length}</p>
${r.changed.length ? `<h2>変化あり（${r.changed.length}）</h2>${sections.join("")}` : ""}
${single("追加", "added", r.added)}
${single("削除", "removed", r.removed)}
</body></html>
`
}

const renderSummary = (r: Result): string => {
  const list = (title: string, names: string[]) =>
    names.length === 0 ? `- ${title}: 0 件` : `- ${title}: ${names.length} 件\n${names.map((n) => `  - \`${n}\``).join("\n")}`
  return [
    "## スクショ差分（merge-base との比較）",
    "",
    list("変化あり", r.changed.map((c) => c.name)),
    list("追加", r.added),
    list("削除", r.removed),
    `- 変化なし: ${r.unchanged.length} 件`,
    "",
    "画像と一覧 HTML は artifact `screenshot-report` にある（変化なし以外のときだけ）。",
    "",
  ].join("\n")
}

const main = () => {
  const [baseDir, headDir, outDir] = process.argv.slice(2)
  if (!baseDir || !headDir || !outDir) {
    console.error("usage: compare.ts <base-dir> <head-dir> <out-dir>")
    process.exit(2)
  }
  if (!existsSync(headDir) || listShots(headDir).length === 0) {
    console.error(`head のスクショがありません: ${headDir}`)
    process.exit(1)
  }
  rmSync(outDir, { recursive: true, force: true })
  mkdirSync(outDir, { recursive: true })
  const result = compare(baseDir, headDir, outDir)
  const hasDiff = result.changed.length + result.added.length + result.removed.length > 0
  if (hasDiff) writeFileSync(join(outDir, "index.html"), renderHtml(result))
  const summary = renderSummary(result)
  writeFileSync(join(outDir, "summary.md"), summary)
  writeFileSync(join(outDir, "result.json"), JSON.stringify({ ...result, hasDiff }, null, 2))
  console.log(summary)
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary)
  if (hasDiff) {
    const { changed, added, removed } = result
    console.log(
      `::notice title=スクショに差分があります::変化あり ${changed.length} / 追加 ${added.length} / 削除 ${removed.length}。artifact screenshot-report の index.html で確認できます`,
    )
  }
}

main()
