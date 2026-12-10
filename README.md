<!-- LANGUAGE_SWITCHER -->
**English** | [한국어](docs/i18n/README.ko.md) | [日本語](docs/i18n/README.ja.md) | [简体中文](docs/i18n/README.zh-CN.md) | [Español](docs/i18n/README.es.md) | [हिन्दी](docs/i18n/README.hi.md)
<!-- /LANGUAGE_SWITCHER -->

# AI Usage Monitor for KDE Plasma 6

A KDE Plasma 6 panel widget that shows the usage limits of AI coding tools: how much of the 5-hour session window and the 7-day weekly window you have used, and how long until each one resets.

This project is a KDE Plasma port of [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor) by Code Zeno, a Windows taskbar widget. The original widget's look (its default classic theme) and its usage polling rules have been adapted to the KDE Plasma 6 environment.

| Dark panel | Light panel |
|---|---|
| ![Widget on a dark panel](docs/images/panel-dark.png) | ![Widget on a light panel](docs/images/panel-light.png) |

- Supported: **Claude Code** and **Codex**. Turn each on or off in the settings; with both on they sit side by side.

## Features

- **Panel:** for each enabled provider, two rows (`5h`, `7d`) of 10-segment bars with the usage percentage and the time until reset beside each bar (`40% 2h`, `6% 3d`), plus a number badge like the original tray icon. A dotted vertical line on each bar marks how much you could have used by now if you spread the limit evenly over its window: usage left of the line means you are within pace, right of it means you are using it faster. For Claude Code, the Fable weekly limit gets its own small column. The badge colour moves from orange through amber to red as usage reaches 50%, 70%, 85% and 95%.
- **Several providers:** as in the original, each provider gets its own block, placed side by side, and the bars shrink to `ceil(10 / number of providers)` segments.
- **Tooltip:** one summary line per provider, for example `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`.
- Codex sends the window lengths itself; a window that is not 7 days (for example the 30-day window of the free plan) is labelled with its own length, such as `30d`.
- **Popup (left click):** per-provider details: session, weekly and per-model limits, extra credits, reset times, last update time, errors and cooldown notices, and a button that opens the provider's usage page.
- **Context menu (right click):** refresh now, open a provider's usage page, update every 1/5/15/60 minutes, and show remaining usage instead of used usage.
- Works on horizontal and vertical panels, follows light and dark Plasma themes, and has no telemetry.

## How it works

| Part | Location | Role |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | Reads each provider's local sign-in, calls its usage API and prints one line of JSON |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | Runs the backend on a timer and draws the panel widget |

Provider-specific code lives only in provider adaptors (`backend/src/providers/<id>/` and the `PROVIDERS` table in `package/contents/code/format.js`). The design and naming rules are in [`docs/DESIGN.md`](docs/DESIGN.md).

## Requirements

- KDE Plasma 6.0 or later (Wayland or X11) with `kpackagetool6`
- A Rust toolchain (`cargo`); [rustup](https://rustup.rs) is recommended. `install.sh` looks for `~/.cargo/bin/cargo` first.
- For Claude Code: be signed in to Claude Code (`~/.claude/.credentials.json`, or the directory set in `CLAUDE_CONFIG_DIR`). When the token has expired, the backend runs `claude -p .` so that Claude Code refreshes its own token, as the original app does, so `claude` must be on your `PATH`.
- For Codex: be signed in to the Codex CLI with a ChatGPT account (`~/.codex/auth.json`, or the directory set in `CODEX_HOME`). An API-key login has no usage limits to show. The backend only reads this file; when the login has expired, run `codex` once so that it renews the login itself.

## Installation

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh` does the following:

1. Builds the backend with `cargo build --release`.
2. Installs it as `~/.local/bin/ai-usage-backend`.
3. Installs the applet with `kpackagetool6 --type Plasma/Applet`, or upgrades it if it is already installed.

Use `scripts/install.sh --no-build` to update only the applet without rebuilding the backend. If the panel does not pick up the new QML after an upgrade, restart Plasma:

```bash
systemctl --user restart plasma-plasmashell
```

### From a release (no Rust needed)

Download `ai-usage-backend-x86_64-linux` and `io.github.kimhongsu.aiusagemonitor.plasmoid` from the [Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) page, then run:

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

The backend binary is statically linked and runs on any x86_64 Linux. To update an installed applet, use `--upgrade` instead of `--install`.

## Adding the widget to a panel

1. Right-click the panel and choose **Add or Manage Widgets…**
2. Search for `AI Usage Monitor` and drag it onto the panel.

## Settings

Right-click the widget and choose **Configure AI Usage Monitor…**

| Setting | Default | Description |
|---|---|---|
| Providers | Claude Code | Providers to show (Claude Code, Codex), in the order they were turned on. At least one must stay on: the last checked box cannot be cleared |
| Update frequency | 15 minutes | 1 to 60 minutes, in 1-minute steps (same as the original) |
| Usage direction | Used | `Used` shows what has been used; `Remaining` shows what is left |
| Show usage badge | On | Shows the number badge |
| Show divider | On | Shows the divider on the left of the widget |
| Show Claude Fable usage separately | On | Shows the Claude Fable weekly limit as its own column in the panel |
| Backend path | Empty | Empty means `$HOME/.local/bin/ai-usage-backend`. Paths starting with `~/` also work |

## Short update intervals and Retry-After

You can update as often as every minute. The backend follows the original app's rules so that it does not hammer the usage API:

- When the usage API answers `429`, the backend stops sending requests to that provider for the `Retry-After` time (at most 15 minutes, 60 seconds when the header is missing). A `5xx` answer pauses requests only when it carries a `Retry-After` header. A successful answer ends the pause.
- During the pause the backend sends no requests and returns the last good data marked as stale. The popup shows the time left before the next request.
- **Refresh now** tries at most once a minute during a pause. A failed try does not move the end of the pause.
- The state is saved per provider in `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/`, so the pause survives a Plasma restart.

The usage API limits requests per account. If other tools or widgets poll the same account, they share that limit, and `429` answers become more likely.

## Troubleshooting

If the widget shows an error, run the backend in a terminal. Diagnostic logs go to stderr, and tokens are never printed.

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| Symptom | What to check |
|---|---|
| `Backend not found` | Run `scripts/install.sh`, or check the backend path in the settings |
| `Claude Code credentials not found` or an authentication error | Run `claude` in a terminal and sign in with `/login` |
| `No Codex ChatGPT login found` or `Codex login expired` | Run `codex` in a terminal (or `codex login` to sign in again) |
| `Usage API rate limited` | A Retry-After pause is active. The widget tries again by itself when it ends |
| `Network error` | Check your connection. The last data stays visible, marked as stale |
| Changes do not show up | `systemctl --user restart plasma-plasmashell` |

Plasma's own log: `journalctl --user -f -t plasmashell`.

## Uninstalling

```bash
scripts/install.sh --uninstall
```

This removes the applet and `~/.local/bin/ai-usage-backend`. The cached state in `~/.local/state/ai-usage-monitor/` is kept; delete it yourself if you no longer need it.

## Development

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

To add a provider, add an adaptor under `backend/src/providers/<id>/`, register it in `backend/src/providers/mod.rs`, and add an entry to the `PROVIDERS` table in `package/contents/code/format.js`. See [`docs/DESIGN.md`](docs/DESIGN.md).

### Making a release

`scripts/release.sh` builds and publishes a GitHub release from `main`:

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

It sets the version in `backend/Cargo.toml`, `backend/Cargo.lock` and `package/metadata.json`, runs the backend tests, builds a statically linked backend for `x86_64-unknown-linux-musl` (ring's C code is compiled with `clang`), and puts the backend, the `.plasmoid` package, `SHA256SUMS` and the release notes in `dist/v<version>/`. After you confirm, it commits `release: <version>`, pushes `main` and the `v<version>` tag, creates the release with those files and checks the uploaded files against `SHA256SUMS`.

- It stops unless the working tree is clean, `main` matches `origin/main`, the tag does not exist yet and `gh` is signed in.
- If anything fails before the commit, or you answer no, the version files are put back.
- The notes list the commit subjects since the previous tag. Use `--notes FILE` for your own notes and `--yes` to skip the question.

## Credits and license

- Original project: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor), Copyright (C) 2026 Code Zeno Pty Ltd, MIT License.
- This port is also released under the MIT License. See [`LICENSE`](LICENSE) for the full text, including the original copyright notice.
- This is an unofficial port. It is not affiliated with or endorsed by Code Zeno or Anthropic.
