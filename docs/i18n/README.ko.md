<!-- LANGUAGE_SWITCHER -->
[English](../../README.md) | **한국어** | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [Español](README.es.md) | [हिन्दी](README.hi.md)
<!-- /LANGUAGE_SWITCHER -->

# AI Usage Monitor for KDE Plasma 6

AI 코딩 도구의 사용량 한도를 보여 주는 KDE Plasma 6 panel widget입니다. 5시간 세션 윈도우와 7일 주간 윈도우를 얼마나 사용했는지, 그리고 각각 초기화(reset)되기까지 남은 시간을 표시합니다.

이 프로젝트는 Windows 작업 표시줄 위젯인 Code Zeno의 [Claude Code Usage Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor)를 KDE Plasma용으로 포팅한 것입니다. 원본 위젯의 외형(기본 classic 테마)과 사용량 polling 규칙을 KDE Plasma 6 환경에 맞게 옮겼습니다.

| 어두운 패널 | 밝은 패널 |
|---|---|
| ![어두운 패널 위의 위젯](../images/panel-dark.png) | ![밝은 패널 위의 위젯](../images/panel-light.png) |

- 지원: **Claude Code**, **Codex**. 설정에서 각각 켜고 끌 수 있고, 둘 다 켜면 나란히 표시됩니다.

## 기능

- **패널:** 활성화된 각 provider마다 10칸짜리 막대 두 줄(`5h`, `7d`)과 막대 오른쪽의 사용률과 초기화까지 남은 시간(`40% 2h`, `6% 3d`)을 표시하고, 원본의 트레이 아이콘처럼 숫자 배지도 함께 보여 줍니다. 막대 위의 세로 점선은 한도를 창 기간 동안 균등하게 썼을 때 지금까지 쓸 수 있었던 양입니다. 사용량이 점선 왼쪽이면 여유가 있고, 오른쪽이면 빨리 쓰고 있다는 뜻입니다. Claude Code는 Fable 주간 한도를 작은 열로 따로 보여 줍니다. 배지 색상은 사용률이 50%, 70%, 85%, 95%에 도달할 때마다 주황색에서 호박색을 거쳐 빨간색으로 바뀝니다.
- **여러 provider:** 원본과 마찬가지로 provider마다 별도의 블록이 나란히 배치되며, 막대는 `ceil(10 / provider 수)`칸으로 줄어듭니다.
- **툴팁:** provider마다 요약 한 줄을 보여 줍니다. 예: `Claude Code 5h: 40.0% (1h 23m) | 7d: 6.0% (4d 15h)`
- Codex는 창 길이를 직접 알려 줍니다. 7일이 아닌 창(예: 무료 요금제의 30일 창)은 `30d`처럼 실제 길이로 표시됩니다.
- **팝업(좌클릭):** provider별 상세 정보로, 세션·주간·모델별 한도, 추가 크레딧, 초기화 시각, 마지막 갱신 시각, 오류 및 cooldown 안내, 그리고 해당 provider의 사용량 페이지를 여는 버튼이 있습니다.
- **컨텍스트 메뉴(우클릭):** 지금 새로고침, provider의 사용량 페이지 열기, 1/5/15/60분마다 갱신, 사용한 양 대신 남은 양 표시를 선택할 수 있습니다.
- 가로 및 세로 패널에서 동작하고, Plasma의 밝은/어두운 테마를 따르며, telemetry는 없습니다.

## 동작 방식

| 구성 요소 | 위치 | 역할 |
|---|---|---|
| backend | `backend/` (Rust) → `~/.local/bin/ai-usage-backend` | 각 provider의 로컬 로그인 정보를 읽고, 사용량 API를 호출한 뒤 JSON 한 줄을 출력합니다 |
| applet | `package/` (QML) → `io.github.kimhongsu.aiusagemonitor` | 타이머로 backend를 실행하고 panel widget을 그립니다 |

provider별 코드는 provider adaptor(`backend/src/providers/<id>/`와 `package/contents/code/format.js`의 `PROVIDERS` 테이블)에만 있습니다. 설계와 명명 규칙은 [`docs/DESIGN.md`](../DESIGN.md)에 있습니다.

## 요구 사항

- `kpackagetool6`이 있는 KDE Plasma 6.0 이상 (Wayland 또는 X11)
- Rust toolchain(`cargo`). [rustup](https://rustup.rs)을 권장합니다. `install.sh`는 `~/.cargo/bin/cargo`를 먼저 찾습니다.
- Claude Code의 경우: Claude Code에 로그인되어 있어야 합니다(`~/.claude/.credentials.json` 또는 `CLAUDE_CONFIG_DIR`에 지정한 디렉터리). 토큰이 만료되면 원본 앱처럼 backend가 `claude -p .`를 실행해 Claude Code가 스스로 토큰을 갱신하도록 하므로, `claude`가 `PATH`에 있어야 합니다.
- Codex의 경우: Codex CLI에 ChatGPT 계정으로 로그인되어 있어야 합니다(`~/.codex/auth.json` 또는 `CODEX_HOME`에 지정한 디렉터리). API key 로그인에는 표시할 사용량 한도가 없습니다. backend는 이 파일을 읽기만 하므로, 로그인이 만료되면 `codex`를 한 번 실행해 Codex가 스스로 갱신하도록 하십시오.

## 설치

```bash
git clone https://github.com/kimhongsu/ai-usage-monitor.git
cd ai-usage-monitor
scripts/install.sh
```

`install.sh`는 다음 작업을 수행합니다.

1. `cargo build --release`로 backend를 빌드합니다.
2. `~/.local/bin/ai-usage-backend`로 설치합니다.
3. `kpackagetool6 --type Plasma/Applet`으로 applet을 설치하며, 이미 설치되어 있으면 업그레이드합니다.

backend를 다시 빌드하지 않고 applet만 갱신하려면 `scripts/install.sh --no-build`를 사용하십시오. 업그레이드 후 패널이 새 QML을 반영하지 않으면 Plasma를 재시작하십시오.

```bash
systemctl --user restart plasma-plasmashell
```

### Release 파일로 설치 (Rust 불필요)

[Releases](https://github.com/kimhongsu/ai-usage-monitor/releases) 페이지에서 `ai-usage-backend-x86_64-linux`와 `io.github.kimhongsu.aiusagemonitor.plasmoid`를 내려받은 뒤 다음을 실행합니다.

```bash
install -Dm755 ai-usage-backend-x86_64-linux ~/.local/bin/ai-usage-backend
kpackagetool6 --type Plasma/Applet --install io.github.kimhongsu.aiusagemonitor.plasmoid
```

backend 바이너리는 정적 링크되어 있어 x86_64 Linux라면 배포판에 상관없이 실행됩니다. 이미 설치된 applet을 갱신할 때는 `--install` 대신 `--upgrade`를 씁니다.

## 패널에 위젯 추가

1. 패널을 우클릭하고 **Add or Manage Widgets…** (위젯 추가 또는 관리)를 선택합니다.
2. `AI Usage Monitor`를 검색해 패널로 드래그합니다.

## 설정

위젯을 우클릭하고 **Configure AI Usage Monitor…** (AI Usage Monitor 설정)를 선택합니다.

| 설정 | 기본값 | 설명 |
|---|---|---|
| Providers | Claude Code | 표시할 provider(Claude Code, Codex)이며, 켠 순서대로 표시됩니다. 최소 하나는 켜져 있어야 하므로 마지막 남은 체크박스는 해제할 수 없습니다 |
| Update frequency | 15 minutes | 1분에서 60분까지 1분 단위로 설정합니다 (원본과 동일) |
| Usage direction | Used | `Used`는 사용한 양을, `Remaining`은 남은 양을 표시합니다 |
| Show usage badge | On | 숫자 배지를 표시합니다 |
| Show divider | On | 위젯 왼쪽에 구분선을 표시합니다 |
| Show Claude Fable usage separately | On | 패널에 Claude Fable 주간 한도를 별도 열로 표시합니다 |
| Backend path | Empty | 비워 두면 `$HOME/.local/bin/ai-usage-backend`를 사용합니다. `~/`로 시작하는 경로도 사용할 수 있습니다 |

## 짧은 갱신 간격과 Retry-After

최소 1분마다 갱신할 수 있습니다. backend는 사용량 API에 과도한 요청을 보내지 않도록 원본 앱의 규칙을 따릅니다.

- 사용량 API가 `429`로 응답하면 backend는 `Retry-After` 시간 동안(최대 15분, 헤더가 없으면 60초) 해당 provider로의 요청을 중단합니다. `5xx` 응답은 `Retry-After` 헤더가 있을 때만 요청을 일시 중단합니다. 성공 응답을 받으면 중단이 해제됩니다.
- 중단 중에는 backend가 요청을 보내지 않고, 마지막으로 받은 정상 데이터를 오래된(stale) 데이터로 표시해 반환합니다. 팝업에는 다음 요청까지 남은 시간이 표시됩니다.
- **Refresh now** (지금 새로고침)는 중단 중에도 최대 1분에 한 번 시도합니다. 시도가 실패해도 중단 종료 시각은 바뀌지 않습니다.
- 상태는 provider별로 `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/`에 저장되므로 Plasma를 재시작해도 중단 상태가 유지됩니다.

사용량 API는 계정 단위로 요청 수를 제한합니다. 같은 계정을 polling하는 다른 도구나 위젯이 있으면 한도를 함께 쓰게 되어 `429` 응답이 더 자주 발생할 수 있습니다.

## 문제 해결

위젯에 오류가 표시되면 터미널에서 backend를 직접 실행해 보십시오. 진단 로그는 stderr로 출력되며, 토큰은 절대 출력되지 않습니다.

```bash
~/.local/bin/ai-usage-backend poll --verbose
```

| 증상 | 확인할 사항 |
|---|---|
| `Backend not found` | `scripts/install.sh`를 실행하거나 설정의 backend 경로를 확인하십시오 |
| `Claude Code credentials not found` 또는 인증 오류 | 터미널에서 `claude`를 실행하고 `/login`으로 로그인하십시오 |
| `No Codex ChatGPT login found` 또는 `Codex login expired` | 터미널에서 `codex`를 실행하십시오(다시 로그인하려면 `codex login`) |
| `Usage API rate limited` | Retry-After 중단이 활성화된 상태입니다. 중단이 끝나면 위젯이 스스로 다시 시도합니다 |
| `Network error` | 네트워크 연결을 확인하십시오. 마지막 데이터는 오래된 데이터로 표시된 채 유지됩니다 |
| 변경 사항이 반영되지 않음 | `systemctl --user restart plasma-plasmashell` |

Plasma 자체 로그: `journalctl --user -f -t plasmashell`

## 제거

```bash
scripts/install.sh --uninstall
```

applet과 `~/.local/bin/ai-usage-backend`가 제거됩니다. `~/.local/state/ai-usage-monitor/`에 캐시된 상태는 그대로 남으므로, 필요 없다면 직접 삭제하십시오.

## 개발

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

provider를 추가하려면 `backend/src/providers/<id>/` 아래에 adaptor를 추가하고, `backend/src/providers/mod.rs`에 등록한 뒤, `package/contents/code/format.js`의 `PROVIDERS` 테이블에 항목을 추가하십시오. [`docs/DESIGN.md`](../DESIGN.md)를 참고하십시오.

### Release 만들기

`scripts/release.sh`는 `main`에서 GitHub release를 빌드하고 공개합니다.

```bash
rustup target add x86_64-unknown-linux-musl   # once
scripts/release.sh 0.3.0 --dry-run            # build and package only, nothing is changed
scripts/release.sh 0.3.0                      # publish v0.3.0
```

`backend/Cargo.toml`, `backend/Cargo.lock`, `package/metadata.json`의 버전을 바꾸고, backend 테스트를 실행한 뒤 `x86_64-unknown-linux-musl`용 정적 링크 backend를 빌드합니다(ring의 C 코드는 `clang`으로 컴파일). backend, `.plasmoid` 패키지, `SHA256SUMS`, release 노트는 `dist/v<version>/`에 만듭니다. 확인하면 `release: <version>`을 커밋하고, `main`과 `v<version>` 태그를 push한 뒤, 이 파일들로 release를 만들고 올라간 파일을 `SHA256SUMS`로 검증합니다.

- 작업 트리가 깨끗하고, `main`이 `origin/main`과 같고, 태그가 아직 없고, `gh`에 로그인되어 있어야 진행합니다.
- 커밋 전에 실패하거나 확인 질문에 아니라고 답하면 버전 파일을 원래대로 되돌립니다.
- 노트에는 이전 태그 이후의 커밋 제목이 들어갑니다. 직접 쓴 노트는 `--notes FILE`, 확인 질문 생략은 `--yes`로 지정합니다.

## 크레딧 및 라이선스

- 원본 프로젝트: [CodeZeno/Claude-Code-Usage-Monitor](https://github.com/CodeZeno/Claude-Code-Usage-Monitor), Copyright (C) 2026 Code Zeno Pty Ltd, MIT License.
- 이 포팅 역시 MIT License로 배포됩니다. 원본 저작권 고지를 포함한 전문은 [`LICENSE`](../../LICENSE)를 참고하십시오.
- 이 프로젝트는 비공식 포팅이며, Code Zeno 또는 Anthropic과 제휴 관계가 없고 이들의 보증을 받지 않았습니다.
