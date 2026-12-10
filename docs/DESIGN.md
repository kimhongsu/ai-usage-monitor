# 설계: AI Usage Monitor (KDE Plasma 6)

AI 코딩 도구의 사용량 한도를 KDE Plasma 6 패널에 보여 주는 위젯입니다.
UI와 Claude Code 조회 로직은 https://github.com/CodeZeno/Claude-Code-Usage-Monitor (Windows, Rust, MIT)를 이식했습니다.

- 지원: Claude Code, Codex

## 이름 규칙

- 프로그램 이름은 **AI Usage Monitor**입니다. 공통 코드(UI, poll 흐름, 상태 저장, cooldown, 출력, 설치 스크립트)에는 특정 도구 이름을 쓰지 않습니다.
- `Claude Code`, `Codex` 같은 이름은 그 도구에 의존하는 **adaptor(provider) 코드**에만 씁니다. 공통 코드는 provider id와 표시 이름을 데이터로만 다룹니다.
- 원본 프로젝트를 가리키는 크레딧 문구(README, LICENSE, metadata)는 예외입니다.

| 항목 | 값 |
|---|---|
| Applet id | `io.github.kimhongsu.aiusagemonitor` |
| Applet 이름 | `AI Usage Monitor` |
| Rust crate / 바이너리 | `ai-usage-backend` |
| 바이너리 설치 위치 | `~/.local/bin/ai-usage-backend` |
| 상태 디렉터리 | `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/` |
| provider id / 표시 이름 | `claude` / `Claude Code`, `codex` / `Codex` |

## 구성

```
backend/                         Rust crate ai-usage-backend
  src/main.rs                    인자 처리 (공통)
  src/poll.rs                    provider별 lock → cooldown → fetch → 저장 → 출력 (공통)
  src/state.rs                   provider별 상태 파일 (공통)
  src/retry_after.rs             Retry-After cooldown (공통, provider별로 따로 적용)
  src/output.rs                  schema 2 JSON (공통)
  src/provider.rs                Provider trait, 공통 UsageData/ProviderError 타입, 등록 목록
  src/providers/claude/          Claude Code adaptor (자격 증명, CLI 토큰 갱신, usage endpoint, 응답 파싱)
  src/providers/codex/           Codex adaptor (auth.json 읽기, wham/usage endpoint, 창 배치, credits 기준값)
package/                         Plasma 6 applet
  contents/ui/main.qml           PlasmoidItem (id: root). backend 실행, 타이머, actions, tooltip
  contents/ui/CompactRepresentation.qml   패널 위젯. provider마다 블록 하나
  contents/ui/UsageRow.qml, SegmentBar.qml, UsageBadge.qml
  contents/ui/FullRepresentation.qml      popup. provider마다 섹션 하나
  contents/ui/configGeneral.qml
  contents/code/format.js        표시 규칙(공통) + provider별 색상표(id로 조회)
scripts/install.sh
```

## Provider 추상화 (backend)

```rust
pub trait Provider {
    fn id(&self) -> &'static str;          // "claude"
    fn name(&self) -> &'static str;        // "Claude Code"
    fn fetch(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError>;
}
```

- `UsageData`(session, weekly, credits, models, source)와 `ProviderError`(kind, message, status, retry_after)는 공통 타입입니다.
- HTTP 에이전트와 Retry-After 처리는 공통 코드에 있고, adaptor는 endpoint, 헤더, 파싱만 담당합니다.
- adaptor가 poll 사이에 기억할 값(예: Codex credits 기준값)은 `UsageData.provider_state`에 넣습니다. 마지막 성공 snapshot과 함께 저장되고 stdout에는 나가지 않으며, 다음 조회에서 `FetchContext::previous()`로 읽습니다.
- cooldown, 마지막 성공 snapshot, 수동 새로고침 probe 시각은 provider별로 저장합니다: `state/providers/<id>.json`, lock은 `<id>.lock`.

## Backend CLI

- `ai-usage-backend poll [--provider <id>]... [--force] [--verbose]`
  - `--provider`를 생략하면 등록된 provider 전체(현재 `claude`, `codex`)를 조회합니다. 모르는 id는 그 provider 항목에 `error.kind = "unknown_provider"`로 냅니다.
  - 항상 stdout에 JSON 한 줄, exit 0. 잘못된 인자만 exit 2. 진단 로그는 `--verbose`일 때 stderr로만 내보내고, 토큰은 절대 출력하지 않습니다.
- `ai-usage-backend providers` : 등록된 provider 목록 JSON `[{"id":"claude","name":"Claude Code"},{"id":"codex","name":"Codex"}]`.

### stdout JSON (schema 2)

```json
{
  "schema": 2,
  "now": 1764800005,
  "providers": [
    {
      "id": "claude",
      "name": "Claude Code",
      "ok": true,
      "stale": false,
      "fetched_at": 1764800000,
      "cooldown_until": null,
      "error": null,
      "session": { "available": true, "percentage": 40.0, "resets_at": 1764807000 },
      "weekly":  { "available": true, "percentage": 6.0,  "resets_at": 1765200000 },
      "credits": { "available": false, "percentage": 0.0, "remaining": 0.0, "total": 0.0, "balance": 0.0 },
      "models":  [ { "id": "fable", "label": "Fable", "available": true, "percentage": 12.0, "resets_at": 1765200000 } ],
      "source": "/home/user/.claude/.credentials.json"
    }
  ]
}
```

- provider 객체 안의 필드 의미는 schema 1과 같습니다. 시각은 epoch 초, percentage는 0~100 사용량("used").
- `weekly.label`: weekly 막대가 7일이 아닌 창일 때만 들어갑니다(예: Codex 무료 요금제 30일 창, 개인 지출 한도 → `"30d"`). 없으면 7d입니다.
- error.kind: `no_credentials | token_expired | auth | rate_limited | network | http | unexpected | unknown_provider`.
- `providers` 배열 순서는 요청 순서를 따릅니다.

## QML 인터페이스

`main.qml`의 `PlasmoidItem { id: root }`:

| property / function | 의미 |
|---|---|
| `root.snapshot` | 마지막 schema 2 객체 또는 null |
| `root.providers` | `snapshot.providers` 중 설정에서 켠 것만, 설정 순서대로 (없으면 []) |
| `root.provider(id)` | id로 provider 객체 조회, 없으면 null |
| `root.loading` | 첫 응답 전 또는 조회 중 |
| `root.nowSec` | 30초마다 갱신되는 epoch 초 |
| `root.refresh(force)` | 즉시 조회 |

설정 (main.xml):

| key | 타입 | 기본값 |
|---|---|---|
| `pollIntervalMinutes` | Int | 15 (1~60) |
| `usageDirection` | String | `used` |
| `showBadge` | Bool | true |
| `showDivider` | Bool | true |
| `enabledProviders` | StringList | `claude` |
| `backendPath` | String | `""` (`$HOME/.local/bin/ai-usage-backend`) |

- 패널 레이아웃은 원본처럼 provider 수에 따라 칸 수를 `ceil(10 / max(1, providerCount))`로 줄이고 블록을 가로로 나란히 둡니다. 블록마다 원본 provider 하나일 때의 모양 그대로 divider, 공백, 5h/7d 라벨 열을 앞에 붙이고(단위 사이 공백 8px), 켜진 provider 수만큼 생기고 없어집니다. 배지는 provider마다 하나씩 붙입니다.
- provider별 색상(막대 fill, 값 텍스트, 배지 색 단계)은 `format.js`의 provider 색상표에서 id로 찾습니다. 원본 기본 테마 값을 쓰고, 모르는 id에는 중립 색을 씁니다.
  - claude: fill `#D97757`, 값 텍스트 `#F09A7A` / `#A94F32`
  - codex: fill `#F5F5F5` / `#1F1F1F`, 값 텍스트 `#F5F5F5` / `#1F1F1F`

## 원본 기본 테마 재현 규칙

(schema 1 시절 규칙과 같습니다. 원본 `src/themes/classic-usage-widget.json`, `theme_expression.rs`의 `format_usage_line`, `widget_tooltip.rs`의 `reset_countdown` 기준.)

- 크기(높이 46 기준): divider x=0 w=2 + x=2 w=1, h=25, y=10. 라벨 x=13, 13px, 폭은 글자 폭. 막대는 라벨 오른쪽 +3px, 칸 수 × 11px − 1, 높이 17, 칸 간격 1, corner radius 2. 1행 y=4, 2행 y=25 (한 줄이면 y=14.5).
  - 원본과 다른 점: 값(`12%`)은 막대 오른쪽 +3px(라벨↔막대 간격과 같음)에 13px 굵게 막대 채움 색으로, 줄끼리 오른쪽 정렬해 씁니다. 그 뒤 +2px에 남은 시간을 라벨 글꼴·색으로 내림한 정수로 씁니다(1일 이상 `6d`, 1시간 이상 `23h`, 그 밖에는 `25m`). 모델 줄과 credits 줄에는 남은 시간을 쓰지 않습니다.
  - 균등 사용 기준선: 5h·7d·모델 막대에 `(창 길이 − 남은 시간) / 창 길이`(표시 방향 반영) 위치의 세로 검은 점선을 긋습니다. 창 길이는 session 5시간, weekly는 `weekly.label`의 일수(없으면 7일), 모델은 7일입니다. credits 줄에는 긋지 않습니다.
  - 라벨 열 폭은 provider마다 `5h`, `7d`, 자기 weekly 라벨(예: `30d`) 중 가장 넓은 글자 폭입니다.
  - 패널 모델 열(Claude Fable)은 설정 `showPanelModel`(기본 켜짐)로 끌 수 있습니다. 켜져 있으면 값 열 끝 +3px에 1행 모델 이름(12px + 1px), 2행 모델 막대(최대 6칸)와 값을 둡니다. 값 열 폭은 지금 보이는 값 중 가장 긴 것에 맞춥니다.
- 공통 색상(dark / light): divider `#505050`/`#A0A0A0`, `#282828`/`#E6E6E6`. 라벨 `#888888`/`#404040`. track `#444444`/`#AAAAAA`. credits `#F5A623`/`#C77700`.
- 배지: provider 기본색에서 시작해 50→70 `#D08540`, 70→85 `#CC8C20`, 85→95 `#C45020`, 95→100 `#B82020`을 opacity로 겹칩니다.

## Codex adaptor

- 로그인: `${CODEX_HOME:-~/.codex}/auth.json`의 `tokens.access_token`, `tokens.account_id` (ChatGPT 로그인만. API key 로그인은 `no_credentials`). 파일은 읽기만 합니다.
- 요청: `GET https://chatgpt.com/backend-api/wham/usage`, 헤더 `Authorization: Bearer`, `ChatGPT-Account-Id`, `User-Agent: codex-cli`. 응답 상태와 Retry-After는 공통 cooldown에 기록합니다.
- 토큰 만료: access token(JWT)의 `exp`가 지났으면 요청하지 않고 `token_expired`. 401/403이면 auth.json을 다시 읽어 바뀐 경우에만 한 번 재시도합니다. 원본처럼 `codex exec`를 실행하지는 않습니다(Codex 사용량을 쓰고 agent를 띄우므로). Codex CLI는 실행될 때 스스로 로그인을 갱신합니다.
- 창 배치(원본 규칙): 슬롯이 아니라 길이로 정합니다. 1일 이상이면 weekly, 아니면 session. 길이가 없으면 primary=session, secondary=weekly. weekly가 7일이 아니면 `weekly.label`에 실제 길이(예: `30d`)를 넣습니다. weekly가 없고 `spend_control.individual_limit`이 있으면 weekly에 넣고 `30d`.
- credits(원본 규칙): balance(credit 단위 문자열)가 오르면 충전으로 보고 기준값을 다시 잡습니다. 한도에 닿았고(`limit_reached`) 기준값보다 줄었을 때만 gauge를 보이며, 금액은 25 credit = 1달러로 환산합니다.
