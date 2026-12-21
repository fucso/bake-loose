# integration

バックエンドを含む結合シナリオを Playwright で動かし、画面ごとのスクショを撮る。
実行方法と運用の規約は [AGENTS.md](../AGENTS.md) の「結合テスト」を参照する。
ここには、Claude Code on the web で動かすために、ユーザーが先に済ませておく環境の設定を書く。

## Claude Code on the web で動かす

環境（Claude Code on the web の environment）の設定で、次の2つを済ませる。

### 1. 環境変数を登録する

| 名前 | 値 |
|---|---|
| `EXTRA_CA_CERT_PATH` | `/root/.ccr/ca-bundle.crt` |

- web のセッションは、外向き通信を独自の CA を持つプロキシに通す。コンテナのビルドと実行にその CA を渡すために必要。
- 値は CA ファイルのパス。CA の中身ではない。
- 登録しない場合は、実行のたびに `EXTRA_CA_CERT_PATH=/root/.ccr/ca-bundle.crt integration/scripts/run.sh` と指定する。
- 設定すると、`integration/compose.extra-ca.yaml` が自動で重なる。このとき全コンテナが host ネットワークで動き、DB は 55432 番を使う。

### 2. ネットワークの許可ホストを追加する

環境のネットワークが「限定」の場合、次のホストを許可する。

| ホスト | 用途 |
|---|---|
| `deb.debian.org` | backend イメージのビルドで `apt-get` が使う |

- ほかのホストが拒否されたときは、ビルドの出力末尾の `[agent-proxy]` の行に、拒否されたホストが出る。

## セッションの中ですること

- Docker デーモンは最初は動いていない。`dockerd` を起動してから `integration/scripts/run.sh` を実行する。
- 初回は Playwright のイメージ（約1.5GB）と Rust のビルドで、数分かかる。2回目以降はキャッシュが効く。
