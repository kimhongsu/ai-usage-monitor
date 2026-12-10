<!-- LANGUAGE_SWITCHER -->
[English](../../README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文** | [Español](README.es.md) | [हिन्दी](README.hi.md)
<!-- /LANGUAGE_SWITCHER -->

# 适用于 KDE Plasma 6 的 AI Usage Monitor

这是一个 KDE Plasma 6 面板小部件，用于显示 AI 编程工具的用量限制：5 小时会话窗口和 7 天每周窗口各已使用多少，以及距离各自重置还有多长时间。

本项目是 Code Zeno 开发的 Windows 任务栏小部件 [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) 的 KDE Plasma 移植版。原小部件的外观（其默认的经典主题）和用量轮询规则已适配到 KDE Plasma 6 环境。

| 深色面板 | 浅色面板 |
|---|---|
| ![深色面板上的小部件](../images/panel-dark.png) | ![浅色面板上的小部件](../images/panel-light.png) |

- 支持：**Claude Code** 和 **Codex**。可在设置中分别开启或关闭，两者都开启时并排显示。

## 功能

- **面板：** 为每个已启用的提供商显示两行（`5h`、`7d`）10 段进度条，进度条右侧附带用量百分比和距重置的时间（`40% 2h`、`6% 3d`）；进度条上的竖向虚线表示把限额在整个窗口期内平均使用时，到目前为止可用的量：用量在虚线左侧说明节奏宽松，在右侧说明用得较快；Claude Code 的 Fable 每周限额单独显示为一个小列，以及与原版托盘图标类似的数字徽章。当用量达到 50%、70%、85% 和 95% 时，徽章颜色依次从橙色经琥珀色变为红色。
- **多个提供商：** 与原版一样，每个提供商拥有各自的区块，并排显示，进度条的段数缩减为 `ceil(10 / 提供商数量)`。
- **工具提示：** 每个提供商一行摘要，例如 `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`。
- Codex 会直接给出窗口长度；不是 7 天的窗口（例如免费方案的 30 天窗口）会按实际长度标注，如 `30d`。
- **弹出窗口（左键单击）：** 每个提供商的详细信息：会话、每周和按模型划分的限制、额外额度、重置时间、最后更新时间、错误和冷却提示，以及一个打开该提供商用量页面的按钮。
- **上下文菜单（右键单击）：** 立即刷新、打开提供商的用量页面、每 1/5/15/60 分钟更新一次，以及显示剩余用量而非已用用量。
- 支持水平和垂直面板，跟随 Plasma 的浅色和深色主题，不含任何遥测。

## 工作原理

| 部分 | 位置 | 作用 |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | 读取各提供商的本地登录信息，调用其用量 API，并输出一行 JSON |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | 按定时器运行 backend，并绘制面板小部件 |

提供商相关的代码仅存在于提供商适配器中（`backend/src/providers/<id>/` 以及 `package/contents/code/format.js` 中的 `PROVIDERS` 表）。设计和命名规则见 [`docs/DESIGN.md`](../DESIGN.md)。

## 系统要求

- KDE Plasma 6.0 或更高版本（Wayland 或 X11），并安装 `kpackagetool6`
- Rust 工具链（`cargo`）；推荐使用 [rustup](https://rustup.rs)。`install.sh` 会优先查找 `~/.cargo/bin/cargo`。
- 对于 Claude Code：需要已登录 Claude Code（`~/.claude/.credentials.json`，或 `CLAUDE_CONFIG_DIR` 所指定的目录）。当令牌过期时，backend 会运行 `claude -p .`，让 Claude Code 自行刷新令牌（与原版应用相同），因此 `claude` 必须位于你的 `PATH` 中。
- 对于 Codex：需要用 ChatGPT 账号登录 Codex CLI（`~/.codex/auth.json`，或 `CODEX_HOME` 所指定的目录）。API key 登录没有可显示的用量限制。backend 只读取该文件；登录过期时，请运行一次 `codex`，让它自行刷新登录。

## 安装

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh` 会执行以下操作：

1. 使用 `cargo build --release` 构建 backend。
2. 将其安装为 `~/.local/bin/ai-usage-backend`。
3. 使用 `kpackagetool6 --type Plasma/Applet` 安装 applet；如果已安装，则进行升级。

使用 `scripts/install.sh --no-build` 可以只更新 applet 而不重新构建 backend。如果升级后面板没有加载新的 QML，请重启 Plasma：

```bash
systemctl --user restart plasma-plasmashell
```

### 从发布版安装（无需 Rust）

从 [Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) 页面下载 `ai-usage-backend-x86_64-linux` 和 `io.github.kimhongsu.aiusagemonitor.plasmoid`，然后运行：

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

后端二进制文件为静态链接，可在任何 x86_64 Linux 上运行。更新已安装的小部件时，请用 `--upgrade` 代替 `--install`。

## 将小部件添加到面板

1. 右键单击面板，选择 **Add or Manage Widgets…**（添加或管理小部件…）
2. 搜索 `AI Usage Monitor`，并将其拖到面板上。

## 设置

右键单击小部件，选择 **Configure AI Usage Monitor…**（配置 AI Usage Monitor…）

| 设置项 | 默认值 | 说明 |
|---|---|---|
| Providers | Claude Code | 要显示的提供商（Claude Code、Codex），按启用的先后顺序排列。至少要保留一个：最后一个勾选的复选框无法取消 |
| Update frequency | 15 minutes | 1 到 60 分钟，以 1 分钟为步长（与原版相同） |
| Usage direction | Used | `Used` 显示已使用的量；`Remaining` 显示剩余的量 |
| Show usage badge | On | 显示数字徽章 |
| Show divider | On | 在小部件左侧显示分隔线 |
| Show Claude Fable usage separately | On | 在面板中将 Claude Fable 每周限额显示为单独的一列 |
| Backend path | 空 | 为空表示 `$HOME/.local/bin/ai-usage-backend`。以 `~/` 开头的路径同样有效 |

## 较短的更新间隔与 Retry-After

你可以将更新间隔缩短到每分钟一次。backend 遵循原版应用的规则，避免频繁请求用量 API：

- 当用量 API 返回 `429` 时，backend 会在 `Retry-After` 指定的时间内（最长 15 分钟；缺少该响应头时为 60 秒）停止向该提供商发送请求。`5xx` 响应只有在带有 `Retry-After` 响应头时才会暂停请求。一次成功的响应会结束暂停。
- 暂停期间，backend 不发送任何请求，并返回最近一次有效的数据，同时标记为过期。弹出窗口会显示距下一次请求的剩余时间。
- 在暂停期间，**Refresh now** 每分钟最多尝试一次。尝试失败不会改变暂停的结束时间。
- 状态按提供商保存在 `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/` 中，因此暂停状态在 Plasma 重启后依然有效。

用量 API 按账户限制请求。如果其他工具或小部件轮询同一个账户，它们会共用该限制，出现 `429` 响应的可能性也会随之增大。

## 故障排查

如果小部件显示错误，请在终端中运行 backend。诊断日志会输出到 stderr，且不会打印令牌。

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| 现象 | 检查项 |
|---|---|
| `Backend not found` | 运行 `scripts/install.sh`，或检查设置中的 backend 路径 |
| `Claude Code credentials not found` 或认证错误 | 在终端中运行 `claude`，并使用 `/login` 登录 |
| `No Codex ChatGPT login found` 或 `Codex login expired` | 在终端中运行 `codex`（重新登录请用 `codex login`） |
| `Usage API rate limited` | Retry-After 暂停正在生效。暂停结束后小部件会自动重试 |
| `Network error` | 检查网络连接。最后一次的数据仍会显示，并标记为过期 |
| 更改没有生效 | `systemctl --user restart plasma-plasmashell` |

Plasma 自身的日志：`journalctl --user -f -t plasmashell`。

## 卸载

```bash
scripts/install.sh --uninstall
```

这会移除 applet 和 `~/.local/bin/ai-usage-backend`。`~/.local/state/ai-usage-monitor/` 中缓存的状态会被保留；如果不再需要，请自行删除。

## 开发

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

要添加提供商，请在 `backend/src/providers/<id>/` 下添加适配器，在 `backend/src/providers/mod.rs` 中注册，并在 `package/contents/code/format.js` 的 `PROVIDERS` 表中添加一项。参见 [`docs/DESIGN.md`](../DESIGN.md)。

### 发布新版本

`scripts/release.sh` 从 `main` 构建并发布 GitHub release：

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

它会修改 `backend/Cargo.toml`、`backend/Cargo.lock` 和 `package/metadata.json` 中的版本号，运行后端测试，构建面向 `x86_64-unknown-linux-musl` 的静态链接后端（ring 的 C 代码用 `clang` 编译），并把后端、`.plasmoid` 包、`SHA256SUMS` 和发布说明放在 `dist/v<version>/` 中。确认后，它会提交 `release: <version>`，推送 `main` 和 `v<version>` 标签，用这些文件创建 release，并用 `SHA256SUMS` 校验上传后的文件。

- 只有在工作区干净、`main` 与 `origin/main` 一致、标签尚不存在且 `gh` 已登录时才会继续。
- 如果在提交前出错，或在确认时回答否，版本文件会被还原。
- 发布说明列出上一个标签以来的提交标题。用 `--notes FILE` 指定自己的说明，用 `--yes` 跳过确认。

## 致谢与许可证

- 原项目：[CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)，Copyright (C) 2026 Code Zeno Pty Ltd，MIT 许可证。
- 本移植版同样以 MIT 许可证发布。完整文本（包括原作者的版权声明）见 [`LICENSE`](../../LICENSE)。
- 这是一个非官方移植版，与 Code Zeno 或 Anthropic 没有任何关联，也未获得其认可。
