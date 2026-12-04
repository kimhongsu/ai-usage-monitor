# AI Usage Monitor for KDE Plasma 6

AI 코딩 도구의 사용량 한도(5시간 session, 7일 weekly 등)를 KDE Plasma 6 패널에 보여 주는 위젯입니다.
Windows용 [Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)의
기본 위젯(classic 테마)과 동작을 Plasma 6로 옮겼습니다.

- 지금 지원하는 provider: **Claude Code**
- 추가 예정: Codex 등 (설정 화면에 "coming soon"으로 보입니다)

화면 구성:

- 패널: 켠 provider마다 `5h`/`7d` 두 줄의 막대와 사용률·리셋까지 남은 시간, 원본 tray 아이콘 형태의 숫자 배지.
  provider가 여럿이면 원본처럼 막대 칸 수를 `ceil(10 / provider 수)`로 줄여 가로로 나란히 놓습니다.
- 마우스를 올리면: 원본 tooltip과 같은 요약(`Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`)을 provider마다 한 줄씩
- 클릭하면: provider마다 5h/7d/모델별 한도/추가 credits 상세, 리셋 시각, 마지막 갱신 시각, 오류·cooldown 안내, 사용량 페이지 버튼
- 오른쪽 클릭: 지금 새로고침, provider별 사용량 페이지 열기, 갱신 주기(1분/5분/15분/1시간), 남은 양 표시 전환

구성은 두 부분입니다.

| 부분 | 위치 | 역할 |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | provider별 자격 증명으로 usage API를 조회하고 JSON 한 줄(schema 2)을 출력 |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | backend를 주기적으로 실행해 패널에 표시 |

설계와 이름 규칙은 [`docs/DESIGN.md`](docs/DESIGN.md)에 있습니다.

## 원본 크레딧과 라이선스

- 원본: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor),
  Copyright (C) 2026 Code Zeno Pty Ltd, MIT License
- 이 프로젝트도 MIT License입니다. 원본 저작권 고지를 포함한 전문은 [`LICENSE`](LICENSE)를 보세요.
- 원본에서 옮긴 것은 기본 위젯 UI와 Claude Code 조회 로직입니다. 다른 provider, Theme Studio, 자동 업데이트는 옮기지 않았습니다.

## 요구 사항

- KDE Plasma 6 (6.0 이상, Wayland/X11 모두), `kpackagetool6`
- Rust toolchain (`cargo`, [rustup](https://rustup.rs) 권장). `install.sh`는 `~/.cargo/bin/cargo`를 먼저 찾습니다.
- Claude Code provider: Claude Code에 로그인되어 있어야 합니다(`~/.claude/.credentials.json`, 또는 `CLAUDE_CONFIG_DIR`).
  토큰이 만료되면 backend가 원본처럼 `claude -p .`를 실행해 Claude Code가 토큰을 갱신하게 하므로 `claude`가 PATH에 있어야 합니다.

## 설치

```bash
git clone <this repository> ai-usage-monitor
cd ai-usage-monitor
scripts/install.sh
```

`install.sh`가 하는 일:

1. `cargo build --release`로 backend를 빌드합니다.
2. `~/.local/bin/ai-usage-backend`에 설치합니다.
3. 이전 이름으로 설치된 것이 있으면 지웁니다(아래 "이전 버전에서 옮겨 오기").
4. `kpackagetool6 --type Plasma/Applet`로 applet을 설치합니다. 이미 설치되어 있으면 upgrade 합니다.

backend를 다시 빌드하지 않고 applet만 갱신하려면 `scripts/install.sh --no-build`를 쓰세요.

upgrade 후 패널에 바뀐 QML이 바로 반영되지 않으면 Plasma를 다시 시작합니다.

```bash
systemctl --user restart plasma-plasmashell
```

### 이전 버전에서 옮겨 오기

이전 버전은 Claude Code 전용 이름(`ai.usagemonitor.claudecode` applet, `claude-usage-backend` 바이너리)으로 설치되었습니다.
`install.sh`는 이 둘이 있으면 안내 로그를 남기고 지웁니다.

- applet id가 바뀌었으므로 패널에 있던 이전 위젯은 사라집니다. 아래 순서로 **AI Usage Monitor**를 다시 추가하세요. 이전 위젯의 설정은 옮겨지지 않습니다.
- 이전 상태 디렉터리 `~/.local/state/claude-usage-monitor/`는 더 이상 쓰지 않습니다. 필요 없으면 직접 지우세요.

## 패널에 추가하기

1. 패널을 오른쪽 클릭 → **Add or Manage Widgets…** (위젯 추가)
2. `AI Usage Monitor`를 검색해 패널로 끌어다 놓습니다.

## 설정

위젯을 오른쪽 클릭 → **Configure AI Usage Monitor…**

| 항목 | 기본값 | 설명 |
|---|---|---|
| Providers | Claude Code | 패널과 popup에 보여 줄 provider. 켠 순서대로 놓입니다. 하나는 꼭 켜 두어야 합니다. backend가 아직 지원하지 않는 provider는 "(coming soon)"으로 비활성 표시됩니다 |
| Update frequency | 15분 | 1~60분, 1분 단위 (원본과 같음). 오른쪽 클릭 메뉴에서도 1분/5분/15분/1시간을 고를 수 있습니다 |
| Usage direction | Used | `Used`는 사용한 비율, `Remaining`은 남은 비율로 표시 (원본 Settings > Display > Usage direction) |
| Show usage badge | 켜짐 | 원본 tray 아이콘처럼 provider마다 사용률 숫자 배지 표시 |
| Show divider | 켜짐 | 패널 위젯 왼쪽 구분선 표시 |
| Backend path | 비어 있음 | 비우면 `$HOME/.local/bin/ai-usage-backend`. `~/`로 시작하는 경로도 됩니다 |

## 1분 주기와 Retry-After cooldown

갱신 주기를 1분으로 짧게 잡아도 API를 과하게 부르지 않도록 backend가 원본 규칙을 provider마다 따로 적용합니다.

- usage API가 `429`를 돌려주면 `Retry-After` 헤더 값만큼(최대 15분, 헤더가 없으면 60초) 요청을 멈춥니다.
  5xx는 `Retry-After` 헤더가 있을 때만 같은 방식으로 멈춥니다. 성공 응답(2xx)을 받으면 cooldown이 풀립니다.
  이 cooldown 동안 backend는 그 provider에 네트워크 요청을 하지 않고 마지막 성공 데이터를 `stale`로 표시해 돌려줍니다.
  popup에는 "Next request in …"으로 남은 시간이 나옵니다.
- **지금 새로고침**(`poll --force`)은 cooldown 중에도 1분에 한 번만 시도합니다(cooldown 시작 또는 직전 시도부터 60초). 이 시도가 실패해도 원래 cooldown 만료 시각은 바뀌지 않습니다.
- 상태는 `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/<id>.json`에 provider별로 저장되므로 Plasma를 다시 시작해도 cooldown이 유지됩니다.
- 위젯은 조회 중에는 다음 타이머 tick을 건너뛰고, 절전에서 깨어나면 몇 초 뒤 한 번 다시 조회합니다.

## 문제 해결

위젯에 오류가 보이면 터미널에서 backend를 직접 실행해 보세요. 진단 로그는 stderr로 나오며 토큰은 출력하지 않습니다.

```bash
~/.local/bin/ai-usage-backend poll --provider claude --verbose
~/.local/bin/ai-usage-backend providers    # backend가 지원하는 provider 목록
```

| 증상 | 확인할 것 |
|---|---|
| `Backend not found` | `scripts/install.sh`를 실행했는지, 설정의 Backend path가 맞는지 |
| `Claude Code credentials not found` / `Claude Code authentication error` | 터미널에서 `claude` 실행 후 `/login` |
| `… is not supported by the backend` | backend를 최신으로 다시 설치하거나 설정에서 그 provider를 끄세요 |
| `Usage API rate limited` | Retry-After cooldown 중입니다. 표시된 시간이 지나면 자동으로 다시 조회합니다 |
| `Network error` | 네트워크 연결. 마지막 데이터는 `stale`로 계속 보입니다 |
| 바뀐 설정/코드가 반영되지 않음 | `systemctl --user restart plasma-plasmashell` |

Plasma 쪽 로그는 `journalctl --user -f -t plasmashell`로 볼 수 있습니다.

## 제거

```bash
scripts/install.sh --uninstall
```

applet과 `~/.local/bin/ai-usage-backend`를 지웁니다(이전 이름으로 남은 applet과 backend도 함께 지웁니다).
캐시 상태(`~/.local/state/ai-usage-monitor/`)는 남겨 두므로 필요하면 직접 지우세요.
