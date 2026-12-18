---
name: pr-screencast
description: |
  画面の見た目や操作が変わる PR について、実際のアプリを Playwright で操作してスクショと録画 GIF を撮り、
  PR コメントへの投稿と PR 説明文の Screencast セクション（常に最新版へ差し替え）で共有する。
  Claude Code on the web での実行が前提。
  使用タイミング: (1) frontend の UI を変えた PR を作成・更新したとき、(2) 「PR にスクショを貼って」「画面録画を付けて」と頼まれたとき
---

# PR Screencast

PR head のアプリを手元で起動し、変更した画面をシナリオどおりに操作して撮影する。結果は 2 か所に載せる。

- **PR コメント**: 撮影のたびに新しく投稿し、このスキルが前に投稿したコメントは「古い版」として折りたたむ。コメントは本文先頭の見えない目印 `<!-- pr-screencast:comment -->` で見分ける。
- **PR 説明文の Screencast セクション**: 最新版だけを載せる。撮り直すと差し替わる。

定型処理は `scripts/` にある。エージェントが考えるのは、撮るかどうかの判断、シナリオ、説明文、撮れた画像の確認の 4 つ。

## 前提

- Claude Code on the web の環境を前提とする。Docker は使えないので、PostgreSQL・cargo・pnpm・Chromium（Playwright）・ffmpeg を直接使う。
- backend はログイン必須。`start-app.sh` が Firebase Auth エミュレーター（firebase-tools）も起動し、backend と frontend をそこに接続する。シナリオは `login(context)` でエミュレーターのユーザーとしてログイン済みの状態から始め、前提データの投入（`seed.ts`）と `schema.sh` も同じユーザーのトークンで動く。ログインの手順は `scripts/emulator-auth.mjs` にあり、結合テストと共有できる。
- GitHub は `gh api`（REST）だけを使う。`gh pr view` などの GraphQL は拒否される。
- 画像は `assets` ブランチに置き、raw URL で埋め込む。リポジトリが public であることが条件。
- 以下の `S` は `.claude/skills/pr-screencast/scripts`。作業ディレクトリは `/tmp/pr-screencast/pr-<番号>/`（`PR_SCREENCAST_DIR` で変更可）。

## 手順

1. **準備**: `S/prepare.sh <PR>` で PR 情報、PR head の worktree、撮影ランナーを用意する。
2. **撮るかの判断**: 出力された変更ファイルとラベルから決める。基準は [references/judge.md](references/judge.md)。撮らない場合は理由をユーザーに報告して終わる。
3. **起動**: `S/start-app.sh <PR>` で DB を作り直し、Auth エミュレーター・backend・frontend を起動する。
4. **シナリオ作成**: `/tmp/pr-screencast/pr-<PR>/runner/screencast.spec.ts` を、この PR の変更を見せる操作に書き換える。書き方は [references/scenario.md](references/scenario.md)。前提データに使える API は `S/schema.sh <PR>` で確認する。
5. **撮影**: `S/record.sh <PR>`。失敗したら [references/troubleshooting.md](references/troubleshooting.md) を見て直し、再実行する。
6. **確認**: `record.sh` が出力する一覧画像 `contact-sheet.png` を Read で開き、見せたい変化が写っているか、キャプションと合っているかを確認する。足りなければ 4 に戻る。
7. **公開**: `S/publish.sh <PR>` で画像を `assets` ブランチに push する。
8. **PR への反映**: [references/notes.md](references/notes.md) に沿って説明を書き、`S/update-pr.mjs <PR> --notes <ファイル>` を実行する。先に `--dry-run` で内容を確認する。
9. **片付け**: `S/stop-app.sh <PR>`。撮影結果は作業ディレクトリの `out/` に残る。
10. **報告**: コメントの URL、撮ったもの、うまくいかなかったことをユーザーに伝える。

PR に新しい commit を push したあとで撮り直すときも、1 から同じ手順で行う。説明文の Screencast セクションは `<!-- pr-screencast:start -->` から `<!-- pr-screencast:end -->` の間だけが差し替わる。他の手段で PR 説明文を書き直すときは、このマーカーと中身を残す。
