# シナリオの書き方

`runner/screencast.spec.ts` は PR #86 を撮った例になっている。これを PR の変更に合わせて書き換える。
`helpers.ts` と `playwright.config.ts` は `prepare.sh` が毎回上書きするので編集しない。

## 何を撮るか

- **変化が 1 本の流れで伝わる順にする**: 操作前 → 操作中 → 結果。スクショは 2〜4 枚。
- **新しく増えた状態を入れる**: 空状態、エラー表示、未入力時の表示などを、PR の説明や変更したコンポーネントから拾う。
- **録画は 15 秒以内を目安にする**: GIF が大きいと PR の表示が重くなる。`record.sh` は 10MB を超えると警告する。

## 書き方

- テストは 1 つだけ書く。録画は 1 テストにつき 1 本できる。
- 撮影は `shot(page, "01-xxx", "キャプション")` で行う。キャプションは PR に表示されるので日本語で短く書く。
- 要素は画面に見える文言で探す（`getByRole`、`getByLabel`、`getByText`）。同じ文言が複数あると strict mode で失敗するので、`getByRole("dialog")` などで範囲を絞る。
- 前提データは `gql(request, ...)` で backend に直接投入する。DB は `start-app.sh` のたびに作り直されるので、名前の一意制約は気にしなくてよい。
- 文字入力は `pressSequentially(..., { delay: 60 })`、画面の切り替わりの後は `pause(page)` を入れる。録画を見る人が追えるようにするため。
- import は `./helpers.ts` と拡張子まで書く（ランナーは ES モジュール）。`__dirname` は使えないので、必要なら `import.meta.dirname` を使う。

## 画面サイズ

既定はスマートフォン幅（390×844）。PC 幅で見せたい変更なら、spec の先頭で `test.use({ viewport: { width: 1280, height: 800 }, video: { mode: "on", size: { width: 1280, height: 800 } } })` と上書きする。
