# 설계: Claude Code Usage Monitor for KDE Plasma 6

원본: https://github.com/CodeZeno/Claude-Code-Usage-Monitor (Windows, Rust, MIT).
로컬 사본: `/tmp/claude-1000/s/645429053402/scratchpad/src/repo` (읽기 전용 참고용).
범위: Claude Code provider만 구현합니다(다른 provider, Theme Studio, updater는 제외).

## 구성

```
backend/            Rust crate. 바이너리 이름: claude-usage-backend
package/            Plasma 6 applet (KPackage)
  metadata.json
  contents/config/main.xml        설정 schema
  contents/config/config.qml      설정 페이지 목록
  contents/ui/main.qml            PlasmoidItem (id: root). 데이터 소스, 타이머, actions, tooltip
  contents/ui/CompactRepresentation.qml   패널 위젯 (원본 기본 테마 재현)
  contents/ui/UsageRow.qml        라벨 + SegmentBar + usage_line 텍스트 한 줄
  contents/ui/SegmentBar.qml      10칸 segmented progress
  contents/ui/UsageBadge.qml      원본 tray 아이콘(숫자 + 색상 경고) 재현
  contents/ui/FullRepresentation.qml      클릭 시 popup (상세)
  contents/ui/configGeneral.qml   설정 페이지
  contents/code/format.js         usage_line, countdown, 색상 계산 (순수 함수)
scripts/install.sh  backend 빌드 + ~/.local/bin 설치 + kpackagetool6 설치/업그레이드
```

Applet id: `ai.usagemonitor.claudecode`

## Backend CLI

- `claude-usage-backend poll` : 사용량을 조회하고 stdout에 JSON 한 개(한 줄)를 출력합니다. 항상 exit 0 (오류도 JSON으로).
- `claude-usage-backend poll --force` : 사용자의 수동 새로고침. 원본 `with_manual_refresh` 규칙을 따릅니다
  (cooldown 중이면 마지막 probe 후 60초가 지나야 한 번 probe).
- 설치 위치: `~/.local/bin/claude-usage-backend`.
- 상태 저장: `${XDG_STATE_HOME:-~/.local/state}/claude-usage-monitor/state.json`
  (마지막 성공 snapshot, Retry-After cooldown, 마지막 probe 시각). 원자적으로 쓰기(temp + rename).
- 원본 동작을 그대로 이식합니다.
  - 자격 증명: `${CLAUDE_CONFIG_DIR:-~/.claude}/.credentials.json`의 `claudeAiOauth.accessToken/expiresAt`. 파일은 절대 수정하지 않습니다.
  - 토큰 만료 시 직접 refresh 하지 않고 원본처럼 `claude -p .`를 실행한 뒤 파일을 다시 읽습니다.
  - `GET https://api.anthropic.com/api/oauth/usage` + `anthropic-beta: oauth-2025-04-20`.
  - 401/403 = auth, 429/5xx/네트워크 = transient(Messages API fallback 금지), 그 외 4xx = unsupported → Messages API fallback.
  - Retry-After 처리(`src/poller/retry_after.rs`): 최대 15분, 없으면 60초. cooldown 중에는 네트워크 요청을 하지 않고 캐시를 돌려줍니다.
  - reset 시각이 빠진 경우에만 Messages API 헤더로 보충.

### stdout JSON (schema 1)

```json
{
  "schema": 1,
  "ok": true,
  "stale": false,
  "fetched_at": 1764800000,
  "now": 1764800005,
  "cooldown_until": null,
  "error": null,
  "session": { "available": true, "percentage": 40.0, "resets_at": 1764807000 },
  "weekly":  { "available": true, "percentage": 6.0,  "resets_at": 1765200000 },
  "credits": { "available": false, "percentage": 0.0, "remaining": 0.0, "total": 0.0, "balance": 0.0 },
  "models":  [ { "id": "fable", "label": "Fable", "available": true, "percentage": 12.0, "resets_at": 1765200000 } ],
  "source": "/home/user/.claude/.credentials.json"
}
```

- 시각은 모두 Unix epoch 초(int). percentage는 0~100 실수(사용량 기준, "used").
- `ok=false`이면 `error = { "kind": "...", "message": "...", "status": 429 | null }`.
  kind: `no_credentials | token_expired | auth | rate_limited | network | http | unexpected`.
  가능하면 마지막 성공 snapshot의 `session/weekly/credits/models`를 함께 넣고 `stale=true`로 표시합니다.
- 데이터가 한 번도 없으면 session/weekly의 `available=false`.

## QML 인터페이스 (main.qml ↔ 다른 QML)

`main.qml`의 `PlasmoidItem { id: root }`가 다음 property를 제공합니다.

| property | 타입 | 의미 |
|---|---|---|
| `root.usage` | var | 마지막으로 받은 JSON 객체(파싱됨). 없으면 null |
| `root.loading` | bool | 첫 응답 전 또는 조회 중 |
| `root.nowSec` | real | 현재 epoch 초. 30초마다 갱신 (countdown 표시용) |
| `root.refresh(force)` | function | 즉시 조회 (`force=true`면 `poll --force`) |

설정 (`Plasmoid.configuration.*`, main.xml):

| key | 타입 | 기본값 | 의미 |
|---|---|---|---|
| `pollIntervalMinutes` | Int | 15 | 1~60분 (원본: 1분 단위, 기본 15분) |
| `usageDirection` | String | `used` | `used` 또는 `remaining` (원본 Settings > Display > Usage direction) |
| `showBadge` | Bool | true | 원본 tray 아이콘 형태의 숫자 배지 표시 |
| `showDivider` | Bool | true | 왼쪽 grip/divider 표시 |
| `backendPath` | String | `""` | 비우면 `$HOME/.local/bin/claude-usage-backend` |

## 원본 기본 테마(classic-usage-widget) 재현 규칙

원본 파일: `src/themes/classic-usage-widget.json`, 계산은 `src/theme_engine/theme_expression.rs`(`format_usage_line`),
countdown은 `src/window/widget_tooltip.rs`(`reset_countdown`).

- 크기(원본 px, 높이 46 기준): divider x=0 w=2 + x=2 w=1, h=25, y=10. 라벨 x=13 w=18. 막대 x=41, 10칸 × 11px − 1 = 109px, 높이 13, 칸 간격 1, corner radius 2.
  텍스트는 막대 오른쪽 +4px, 폭 62. 1행 y=5, 2행 y=28. 패널 높이에 맞춰 비례 축소/확대.
- 색상(dark / light):
  - divider 왼쪽 `#505050` / `#A0A0A0`, 오른쪽 `#282828` / `#E6E6E6`
  - 라벨(`5h`, `7d`) `#888888` / `#404040`
  - 막대 fill `#D97757`, track `#444444` / `#AAAAAA`
  - 값 텍스트 `#F09A7A` / `#A94F32`
  - credits 막대·텍스트 `#F5A623` / `#C77700` (텍스트 `$0.00` 형식, 7d 행을 대체)
- 배지(tray 아이콘): 배경 `#D97757`, 50%→70% `#D08540`, 70→85 `#CC8C20`, 85→95 `#C45020`, 95→100 `#B82020`
  각 단계 opacity = clamp((p − 시작) / 구간폭, 0, 1)로 겹쳐 그림. 숫자는 흰색 bold, 정수 반올림.
- 라이트/다크 판단: `Kirigami.Theme.backgroundColor`의 밝기.
