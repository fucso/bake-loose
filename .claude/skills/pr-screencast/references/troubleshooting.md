# うまくいかないとき

| 症状 | 原因 | 対処 |
| --- | --- | --- |
| `start-app.sh` が「ポートが使用中」で止まる | 前回の起動が残っている | `stop-app.sh <PR>` を実行してから再実行する |
| backend が起動しない | マイグレーションの失敗、ビルドエラー | `backend.log` を見る。マイグレーションの失敗は `start-app.sh` の出力に出る |
| `Cannot find package '@playwright/test'` | ランナーを使わずに実行した | `record.sh` 経由で実行する。ランナーが壊れていれば `runner/node_modules` を消して `prepare.sh` を再実行する |
| `strict mode violation` | 同じ文言の要素が複数ある | `getByRole("dialog")` などで範囲を絞る。`exact: true` を付ける |
| `toBeVisible` が時間切れ | 文言の違い、データ不足 | `runner/test-results/*/error-context.md` にその時点の画面構造があるので、それに合わせる |
| 「録画は 1 本の想定」で止まる | テストが複数ある | テストを 1 つにまとめる |
| `publish.sh` が private で止まる | private リポジトリでは raw URL の画像が表示されない | この方式は使えない。撮影結果（`out/`）を手で PR に貼るようユーザーに伝える |
| `assets` への push が拒否される | セッションの権限で作業ブランチ以外への push が止められた | ユーザーに `assets` ブランチへの push の許可を求める |
| PR 説明文の Screencast セクションが消えた | 他の手段で説明文を書き直した | `update-pr.mjs` を再実行すれば末尾に追加し直される |
| 前の撮影コメントが折りたたまれない | 目印 `<!-- pr-screencast:comment -->` が無い、または別のアカウントが投稿した | 目印は本文の先頭にある必要がある。他のアカウントのコメントは編集できないので手で閉じてもらう |
