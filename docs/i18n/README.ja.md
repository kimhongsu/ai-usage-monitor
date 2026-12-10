<!-- LANGUAGE_SWITCHER -->
[English](../../README.md) | [한국어](README.ko.md) | **日本語** | [简体中文](README.zh-CN.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)
<!-- /LANGUAGE_SWITCHER -->

# AI Usage Monitor for KDE Plasma 6

AI コーディングツールの利用制限を表示する KDE Plasma 6 用パネルウィジェットです。5 時間のセッションウィンドウと 7 日間の週間ウィンドウをどれだけ使ったか、またそれぞれがリセットされるまでの残り時間を確認できます。

このプロジェクトは、Code Zeno による Windows タスクバー用ウィジェット [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) を KDE Plasma に移植したものです。元のウィジェットの外観（デフォルトのクラシックテーマ）と利用状況のポーリングルールを、KDE Plasma 6 環境に合わせて取り入れています。

| ダークパネル | ライトパネル |
|---|---|
| ![ダークパネル上のウィジェット](../images/panel-dark.png) | ![ライトパネル上のウィジェット](../images/panel-light.png) |

- 対応: **Claude Code** と **Codex**。設定でそれぞれオン/オフでき、両方オンにすると横に並んで表示されます。

## 機能

- **パネル:** 有効にした各プロバイダーについて、10 セグメントのバーを 2 行（`5h`、`7d`）表示し、各バーの右に使用率とリセットまでの時間（`40% 2h`、`6% 3d`）を添えます。バー上の縦の点線は、上限を期間中に均等に使った場合に現時点までに使えた量を示します。使用量が点線より左なら余裕があり、右なら速いペースで使っていることになります。Claude Code では Fable の週間上限を小さな別の列で表示します。元のトレイアイコンと同様の数字バッジも表示されます。バッジの色は、使用率が 50%、70%、85%、95% に達するにつれて、オレンジ、アンバー、赤へと変化します。
- **複数プロバイダー:** 元のアプリと同じく、プロバイダーごとに独立したブロックが横に並び、バーは `ceil(10 / プロバイダー数)` セグメントに縮小されます。
- **ツールチップ:** プロバイダーごとに 1 行のサマリーを表示します。例: `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`
- Codex はウィンドウの長さを自ら返します。7 日ではないウィンドウ（例: 無料プランの 30 日ウィンドウ）は `30d` のように実際の長さで表示されます。
- **ポップアップ（左クリック）:** プロバイダーごとの詳細を表示します。セッション、週間、モデル別の制限、追加クレジット、リセット時刻、最終更新時刻、エラーとクールダウンの通知、およびプロバイダーの利用状況ページを開くボタンがあります。
- **コンテキストメニュー（右クリック）:** 今すぐ更新、プロバイダーの利用状況ページを開く、1/5/15/60 分ごとの更新、使用量の代わりに残り使用量を表示する、といった操作ができます。
- 水平・垂直どちらのパネルでも動作し、Plasma のライト／ダークテーマに追従します。テレメトリーはありません。

## 仕組み

| 部分 | 場所 | 役割 |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | 各プロバイダーのローカルのサインイン情報を読み取り、利用状況 API を呼び出して、JSON を 1 行で出力します |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | タイマーで backend を実行し、パネルウィジェットを描画します |

プロバイダー固有のコードは、プロバイダーアダプター（`backend/src/providers/<id>/` と `package/contents/code/format.js` の `PROVIDERS` テーブル）にのみ置きます。設計と命名規則は [`docs/DESIGN.md`](../DESIGN.md) を参照してください。

## 必要なもの

- KDE Plasma 6.0 以降（Wayland または X11）と `kpackagetool6`
- Rust ツールチェーン（`cargo`）。[rustup](https://rustup.rs) を推奨します。`install.sh` はまず `~/.cargo/bin/cargo` を探します。
- Claude Code を使う場合: Claude Code にサインインしている必要があります（`~/.claude/.credentials.json`、または `CLAUDE_CONFIG_DIR` で指定したディレクトリ）。トークンの有効期限が切れている場合、元のアプリと同様に、backend が `claude -p .` を実行して Claude Code 自身にトークンを更新させます。そのため、`claude` が `PATH` 上にある必要があります。
- Codex を使う場合: Codex CLI に ChatGPT アカウントでサインインしている必要があります（`~/.codex/auth.json`、または `CODEX_HOME` で指定したディレクトリ）。API キーでのログインには表示できる使用量の上限がありません。backend はこのファイルを読むだけなので、ログインの有効期限が切れたら `codex` を一度実行し、Codex 自身に更新させてください。

## インストール

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh` は次の処理を行います。

1. `cargo build --release` で backend をビルドします。
2. `~/.local/bin/ai-usage-backend` としてインストールします。
3. `kpackagetool6 --type Plasma/Applet` で applet をインストールします。すでにインストール済みの場合はアップグレードします。

backend を再ビルドせずに applet だけを更新するには、`scripts/install.sh --no-build` を使います。アップグレード後にパネルが新しい QML を読み込まない場合は、Plasma を再起動してください。

```bash
systemctl --user restart plasma-plasmashell
```

### リリースからインストール（Rust 不要）

[Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) ページから `ai-usage-backend-x86_64-linux` と `io.github.kimhongsu.aiusagemonitor.plasmoid` をダウンロードし、次を実行します。

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

バックエンドのバイナリは静的リンクされているため、x86_64 の Linux であればディストリビューションを問わず動作します。インストール済みのアプレットを更新するときは `--install` の代わりに `--upgrade` を使います。

## パネルへのウィジェットの追加

1. パネルを右クリックし、**Add or Manage Widgets…**（ウィジェットを追加・管理）を選びます。
2. `AI Usage Monitor` を検索し、パネルにドラッグします。

## 設定

ウィジェットを右クリックし、**Configure AI Usage Monitor…**（AI Usage Monitor を設定）を選びます。

| 設定 | デフォルト | 説明 |
|---|---|---|
| Providers | Claude Code | 表示するプロバイダー（Claude Code、Codex）。オンにした順に並びます。少なくとも 1 つはオンのままにする必要があり、最後に残ったチェックボックスは外せません |
| Update frequency | 15 minutes | 1 分から 60 分まで、1 分刻み（元のアプリと同じ） |
| Usage direction | Used | `Used` は使用済みの量を、`Remaining` は残りの量を表示します |
| Show usage badge | On | 数字バッジを表示します |
| Show divider | On | ウィジェットの左側に区切り線を表示します |
| Show Claude Fable usage separately | On | パネルに Claude Fable の週間上限を別の列で表示します |
| Backend path | Empty | 空の場合は `$HOME/.local/bin/ai-usage-backend` を使います。`~/` で始まるパスも使えます |

## 短い更新間隔と Retry-After

更新は最短で 1 分ごとに行えます。利用状況 API に過剰な負荷をかけないよう、backend は元のアプリのルールに従います。

- 利用状況 API が `429` を返した場合、backend は `Retry-After` の時間（最大 15 分、ヘッダーがない場合は 60 秒）の間、そのプロバイダーへのリクエストを停止します。`5xx` の応答では、`Retry-After` ヘッダーが付いている場合にのみリクエストを一時停止します。成功した応答が返ると、一時停止は解除されます。
- 一時停止中、backend はリクエストを送信せず、最後に取得できた正常なデータを古い（stale）ものとしてマークして返します。ポップアップには、次のリクエストまでの残り時間が表示されます。
- **Refresh now**（今すぐ更新）は、一時停止中でも 1 分に 1 回まで試行します。試行に失敗しても、一時停止の終了時刻は変わりません。
- 状態はプロバイダーごとに `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/` に保存されるため、Plasma を再起動しても一時停止は維持されます。

利用状況 API のリクエスト制限はアカウント単位です。同じアカウントを他のツールやウィジェットがポーリングしている場合は制限を共有するため、`429` が返りやすくなります。

## トラブルシューティング

ウィジェットにエラーが表示された場合は、ターミナルで backend を実行してください。診断ログは stderr に出力され、トークンが出力されることはありません。

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| 症状 | 確認すること |
|---|---|
| `Backend not found` | `scripts/install.sh` を実行するか、設定の backend パスを確認してください |
| `Claude Code credentials not found` または認証エラー | ターミナルで `claude` を実行し、`/login` でサインインしてください |
| `No Codex ChatGPT login found` または `Codex login expired` | ターミナルで `codex` を実行してください（再サインインは `codex login`） |
| `Usage API rate limited` | Retry-After による一時停止中です。終了すると、ウィジェットが自動的に再試行します |
| `Network error` | 接続を確認してください。最後に取得したデータは、古いものとしてマークされたまま表示されます |
| 変更が反映されない | `systemctl --user restart plasma-plasmashell` |

Plasma 自体のログ: `journalctl --user -f -t plasmashell`

## アンインストール

```bash
scripts/install.sh --uninstall
```

これにより、applet と `~/.local/bin/ai-usage-backend` が削除されます。`~/.local/state/ai-usage-monitor/` にキャッシュされた状態は残ります。不要であれば、ご自身で削除してください。

## 開発

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

プロバイダーを追加するには、`backend/src/providers/<id>/` にアダプターを追加し、`backend/src/providers/mod.rs` に登録し、`package/contents/code/format.js` の `PROVIDERS` テーブルにエントリーを追加します。[`docs/DESIGN.md`](../DESIGN.md) を参照してください。

### リリースの作成

`scripts/release.sh` は `main` から GitHub リリースをビルドして公開します。

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

`backend/Cargo.toml`、`backend/Cargo.lock`、`package/metadata.json` のバージョンを書き換え、バックエンドのテストを実行し、`x86_64-unknown-linux-musl` 向けに静的リンクしたバックエンドをビルドします（ring の C コードは `clang` でコンパイル）。バックエンド、`.plasmoid` パッケージ、`SHA256SUMS`、リリースノートは `dist/v<version>/` に作られます。確認すると `release: <version>` をコミットし、`main` と `v<version>` タグを push し、これらのファイルでリリースを作成して、アップロードされたファイルを `SHA256SUMS` で検証します。

- 作業ツリーがクリーンで、`main` が `origin/main` と一致し、タグがまだ存在せず、`gh` にサインインしている場合にだけ進みます。
- コミット前に失敗した場合や確認で「いいえ」と答えた場合は、バージョンファイルを元に戻します。
- ノートには前のタグ以降のコミットの件名が入ります。独自のノートは `--notes FILE`、確認の省略は `--yes` で指定します。

## クレジットとライセンス

- 元のプロジェクト: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)、Copyright (C) 2026 Code Zeno Pty Ltd、MIT License。
- この移植版も MIT License の下で公開されています。元の著作権表示を含む全文は [`LICENSE`](../../LICENSE) を参照してください。
- これは非公式の移植版です。Code Zeno および Anthropic とは提携しておらず、承認も受けていません。
