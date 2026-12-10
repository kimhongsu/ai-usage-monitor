.pragma library

// 원본 Claude-Code-Usage-Monitor(Windows)의 표시 규칙을 옮긴 순수 함수 모음.
//
// - usage_line      : src/theme_engine/theme_expression.rs `format_usage_line`
// - duration_short  : 같은 파일 `format_duration_short` / `format_half_step`
// - reset_countdown : src/window/widget_tooltip.rs `reset_countdown`
// - poll 상태       : src/window.rs `poll_display_state`
// - display/headline: src/theme_engine/theme_data_context.rs `insert_provider`
// - 색상/배지       : src/themes/classic-usage-widget.json (main, <provider>-tray-icon)
//
// 입력 `usage`는 backend `poll` 출력(schema 2)의 provider 객체 하나입니다
// (`snapshot.providers[i]`: ok, stale, error, session, weekly, credits, models ...).
//
// provider에 따라 달라지는 데이터(표시 이름, 색상, 배지 모양, 사용량 페이지 URL,
// 로그인 안내, 패널에 따로 보여 줄 모델)는 아래 PROVIDERS 표 한 곳에만 둡니다.
// 나머지 함수와 QML은 provider id로 이 표를 조회할 뿐 특정 provider를 알지 못합니다.

var DEFAULT_STRINGS = {
    sessionWindow: "5h",
    weeklyWindow: "7d",
    now: "now",
    day: "d",
    hour: "h",
    minute: "m",
    second: "s"
};

// 원본 classic-usage-widget 기본 테마의 provider 공통 색상 (dark / light)
var DARK_PALETTE = {
    dividerLeft: "#505050",
    dividerRight: "#282828",
    label: "#888888",
    track: "#444444",
    credits: "#F5A623",
    pace: "#000000"
};

var LIGHT_PALETTE = {
    dividerLeft: "#A0A0A0",
    dividerRight: "#E6E6E6",
    label: "#404040",
    track: "#AAAAAA",
    credits: "#C77700",
    pace: "#000000"
};

// ---------------------------------------------------------------------------
// Provider 표 (provider 전용 데이터는 여기에만)
//
//   name          backend가 이름을 주지 않을 때(첫 응답 전 등) 쓰는 표시 이름
//   supported     backend가 조회할 수 있는가 (false면 설정에서 고를 수 없음)
//   enabledByDefault  enabledProviders가 비었을 때 켤 provider
//   usageUrl      사용량 웹 페이지 ("" = 없음, 메뉴/버튼 숨김)
//   loginHint     인증 오류일 때 보여 줄 안내 ("" = 일반 문구)
//   panelModel    패널에 따로 열/줄을 두는 모델 id (models[].id, "" = 없음)
//   colors        dark/light: fill(막대), value(값 텍스트), modelFill, modelValue
//   badge         배지(원본 <id>-tray-icon) 모양
//     style "steps"  : base 사각형 위에 경고 단계 색을 opacity로 겹침
//     style "outline": outer 사각형 안에 fill 사각형(inset 3/64). headline이
//                      highAt 이상이면 outline/fill 색을 뒤집음. 데이터가 없으면 placeholder 글자
// ---------------------------------------------------------------------------
var PROVIDERS = {
    claude: {
        name: "Claude Code",
        supported: true,
        enabledByDefault: true,
        usageUrl: "https://claude.ai/settings/usage",
        loginHint: "Run 'claude' in a terminal, then use '/login' and follow the prompts.",
        panelModel: "fable",
        colors: {
            dark: { fill: "#D97757", value: "#F09A7A", modelFill: "#7C6BB0", modelValue: "#B5A8E0" },
            light: { fill: "#D97757", value: "#A94F32", modelFill: "#7C6BB0", modelValue: "#5B4B8A" }
        },
        // claude-tray-icon: 레이어 표시는 headline.percentage > start,
        // opacity는 session.percentage 기준 (원본 테마 그대로의 동작).
        badge: {
            style: "steps",
            base: "#D97757",
            radius: 1,
            text: "#FFFFFF",
            placeholder: "",
            steps: [
                { color: "#D08540", start: 50, span: 20 },
                { color: "#CC8C20", start: 70, span: 15 },
                { color: "#C45020", start: 85, span: 10 },
                { color: "#B82020", start: 95, span: 5 }
            ]
        }
    },
    codex: {
        name: "Codex",
        supported: true,
        enabledByDefault: false,
        usageUrl: "https://chatgpt.com/codex/settings/usage",
        loginHint: "Run 'codex login' in a terminal and follow the prompts.",
        panelModel: "",
        colors: {
            dark: { fill: "#F5F5F5", value: "#F5F5F5", modelFill: "#F5F5F5", modelValue: "#F5F5F5" },
            light: { fill: "#1F1F1F", value: "#1F1F1F", modelFill: "#1F1F1F", modelValue: "#1F1F1F" }
        },
        // codex-tray-icon
        badge: {
            style: "outline",
            outer: "#FFFFFF",
            fill: "#111111",
            text: "#FFFFFF",
            highAt: 90,
            radius: 3,
            innerRadius: 1,
            placeholder: "C"
        }
    }
};

// 표에 없는 provider id: 중립 색 (원본 기본 테마 공통 회색 계열).
var NEUTRAL_COLORS = {
    dark: { fill: "#B0B0B0", value: "#D0D0D0", modelFill: "#B0B0B0", modelValue: "#D0D0D0" },
    light: { fill: "#5A5A5A", value: "#3A3A3A", modelFill: "#5A5A5A", modelValue: "#3A3A3A" }
};

function neutralBadge(id) {
    return {
        style: "outline",
        outer: "#FFFFFF",
        fill: "#5A5A5A",
        text: "#FFFFFF",
        highAt: 90,
        radius: 3,
        innerRadius: 1,
        placeholder: String(id || "?").charAt(0).toUpperCase()
    };
}

// id로 provider 정보를 돌려줍니다. 모르는 id도 항상 같은 모양의 객체를 돌려줍니다.
function providerInfo(id) {
    var p = PROVIDERS.hasOwnProperty(id) ? PROVIDERS[id] : null;
    if (p) {
        return p;
    }
    return {
        name: String(id || ""),
        supported: true,
        enabledByDefault: false,
        usageUrl: "",
        loginHint: "",
        panelModel: "",
        colors: NEUTRAL_COLORS,
        badge: neutralBadge(id)
    };
}

// 설정 화면에 나열할 알려진 provider id (표 순서).
function knownProviderIds() {
    var out = [];
    for (var id in PROVIDERS) {
        out.push(id);
    }
    return out;
}

function defaultProviderIds() {
    var out = [];
    for (var id in PROVIDERS) {
        if (PROVIDERS[id].enabledByDefault) {
            out.push(id);
        }
    }
    return out;
}

// 표시 이름: backend가 준 name을 먼저, 없으면 표의 name, 그것도 없으면 id.
function providerName(id, usage) {
    if (usage && usage.name) {
        return String(usage.name);
    }
    return providerInfo(id).name || String(id || "");
}

function providerColors(id, dark) {
    var c = providerInfo(id).colors || NEUTRAL_COLORS;
    return dark ? c.dark : c.light;
}

function panelModelId(id) {
    return providerInfo(id).panelModel || "";
}

// 패널 블록 하나의 배치 상태 (원본 classic-usage-widget의 render 조건들).
//   weeklyOnly : 7d만 있음 (`weekly.available && !session.available`)
//   modelId    : 패널에 따로 보여 줄 모델 id ("" = 없음)
//   modelRow   : weeklyOnly이고 모델이 있으면 2행이 모델 주간 한도
//   modelColumn: 5h가 있고 모델이 있으면 오른쪽에 모델 열 (1행 모델 이름, 2행 막대)
// showModel이 false면(설정 showPanelModel) 패널 모델을 따로 보이지 않습니다. 생략하면 true.
function panelLayout(usage, providerId, showModel) {
    var weeklyOnly = windowAvailable(usage, "weekly") && !windowAvailable(usage, "session");
    var modelId = showModel === false ? "" : panelModelId(providerId);
    var hasModel = modelId !== "" && modelAvailable(usage, modelId);
    return {
        weeklyOnly: weeklyOnly,
        modelId: modelId,
        modelAvailable: hasModel,
        modelRow: weeklyOnly && hasModel,
        modelColumn: hasModel && !weeklyOnly
    };
}

// 원본 classic-usage-widget: 켜진 provider 수에 따른 막대 칸 수 `ceil(10 / max(1, providers.count))`.
// weekly 막대의 창 라벨. backend가 다른 창(예: Codex 개인 지출 한도 "30d")을
// weekly에 넣으면 weekly.label을 주고, 없으면 기본 라벨(7d)을 씁니다.
function weeklyLabel(usage, fallback) {
    var label = usage && usage.weekly && usage.weekly.label;
    return label ? String(label) : fallback;
}

function segmentsForCount(count) {
    return Math.ceil(10 / Math.max(1, Math.floor(num(count, 1))));
}

function strings(overrides) {
    var out = {};
    for (var key in DEFAULT_STRINGS) {
        out[key] = DEFAULT_STRINGS[key];
    }
    if (overrides) {
        for (var k in overrides) {
            if (overrides[k] !== undefined && overrides[k] !== null) {
                out[k] = overrides[k];
            }
        }
    }
    return out;
}

function num(value, fallback) {
    var n = Number(value);
    return (value === null || value === undefined || !isFinite(n)) ? fallback : n;
}

function clamp(value, lo, hi) {
    return Math.min(hi, Math.max(lo, value));
}

// Rust `format!("{:.0}")`와 같게 정확히 .5인 경우 짝수 쪽으로 반올림합니다.
function roundHalfEven(value) {
    var floor = Math.floor(value);
    var diff = value - floor;
    if (diff > 0.5) {
        return floor + 1;
    }
    if (diff < 0.5) {
        return floor;
    }
    return (floor % 2 === 0) ? floor : floor + 1;
}

// `{value:0}` 포맷: 정수 반올림. "-0"은 "0"으로.
function formatInteger(value) {
    var r = roundHalfEven(num(value, 0));
    return r === 0 ? "0" : String(r);
}

function formatHalfStep(value, suffix) {
    var rounded = Math.round(value * 2) / 2;
    if (Math.abs(rounded - Math.trunc(rounded)) < 1e-4) {
        return rounded.toFixed(0) + suffix;
    }
    return rounded.toFixed(1) + suffix;
}

// 원본 format_duration_short: 막대 옆 `40% · 2h`의 시간 부분.
function formatDurationShort(seconds, overrides) {
    var s = strings(overrides);
    seconds = Math.round(Math.max(0, num(seconds, 0)));
    if (seconds >= 86400) {
        if (seconds >= 864000) {
            var days = Math.floor(seconds / 86400) + ((seconds % 86400) >= 43200 ? 1 : 0);
            return days + s.day;
        }
        return formatHalfStep(seconds / 86400, s.day);
    }
    if (seconds >= 3600) {
        if (seconds >= 36000) {
            var hours = Math.floor((seconds + 1800) / 3600);
            return hours >= 24 ? ("1" + s.day) : (hours + s.hour);
        }
        return formatHalfStep(seconds / 3600, s.hour);
    }
    if (seconds >= 60) {
        return Math.min(59, Math.floor((seconds + 30) / 60)) + s.minute;
    }
    if (seconds > 0) {
        return seconds + s.second;
    }
    return s.now;
}

// 원본 reset_countdown: tooltip/popup용 두 단위 표기 (`2d 5h`, `3h 12m`, `7m`, `42s`, `now`).
function resetCountdown(resetsAt, nowSec, overrides) {
    var s = strings(overrides);
    var seconds = Math.floor(Math.max(0, num(resetsAt, 0) - num(nowSec, 0)));
    var days = Math.floor(seconds / 86400);
    var hours = Math.floor((seconds % 86400) / 3600);
    var minutes = Math.floor((seconds % 3600) / 60);
    if (days > 0) {
        return days + s.day + " " + hours + s.hour;
    }
    if (hours > 0) {
        return hours + s.hour + " " + minutes + s.minute;
    }
    if (minutes > 0) {
        return minutes + s.minute;
    }
    if (seconds > 0) {
        return seconds + s.second;
    }
    return s.now;
}

// `.display` 값: 설정 usageDirection이 remaining이면 100 - used.
function displayValue(percentage, direction) {
    var p = num(percentage, 0);
    return direction === "remaining" ? 100 - p : p;
}

function section(usage, key) {
    return (usage && usage[key] && typeof usage[key] === "object") ? usage[key] : null;
}

function windowAvailable(usage, key) {
    var w = section(usage, key);
    return !!(w && w.available);
}

function creditsAvailable(usage) {
    return windowAvailable(usage, "credits");
}

// 원본 `<provider>.available` (provider 데이터가 있는가)에 해당합니다.
function providerAvailable(usage) {
    return windowAvailable(usage, "session") || windowAvailable(usage, "weekly")
        || creditsAvailable(usage);
}

function isAuthError(usage) {
    var kind = usage && usage.error ? usage.error.kind : "";
    return kind === "auth" || kind === "token_expired" || kind === "no_credentials";
}

// 원본 poll_display_state:
// - 첫 응답 전: loading (`--`)
// - 성공: pollOk
// - 실패해도 쓸 수 있는 stale 데이터가 있고 인증 오류가 아니면: pollOk (값을 그대로 표시)
// - 그 외 실패: hasError (`!`, 배지 숫자 숨김)
function pollState(usage, loading) {
    if (!usage) {
        return { loading: true, pollOk: false, hasError: false };
    }
    if (usage.ok) {
        return { loading: false, pollOk: true, hasError: false };
    }
    var usableStale = !!usage.stale && providerAvailable(usage) && !isAuthError(usage);
    return { loading: false, pollOk: usableStale, hasError: !usableStale };
}

function windowPercentage(usage, key) {
    var w = section(usage, key);
    return w ? num(w.percentage, 0) : 0;
}

// 막대 값 (`<provider>.session.display` 등).
function windowDisplay(usage, key, direction) {
    return displayValue(windowPercentage(usage, key), direction);
}

function findModel(usage, modelId) {
    var models = usage && usage.models;
    if (!models || !models.length) {
        return null;
    }
    for (var i = 0; i < models.length; ++i) {
        if (models[i] && models[i].id === modelId) {
            return models[i];
        }
    }
    return null;
}

function modelAvailable(usage, modelId) {
    var m = findModel(usage, modelId);
    return !!(m && m.available);
}

function modelDisplay(usage, modelId, direction) {
    var m = findModel(usage, modelId);
    return displayValue(m ? num(m.percentage, 0) : 0, direction);
}

function formatLine(display, resetsAt, nowSec, overrides) {
    var text = formatInteger(display) + "%";
    var reset = num(resetsAt, 0);
    if (reset <= 0) {
        return text;
    }
    return text + " · " + formatDurationShort(reset - num(nowSec, 0), overrides);
}

// 패널 값 옆의 남은 시간: 내림한 정수. 1일 이상 "6d", 1시간 이상 "23h", 그 밖에는 분 "25m".
function resetShort(seconds) {
    seconds = Math.max(0, num(seconds, 0));
    if (seconds <= 0) {
        return "";
    }
    if (seconds >= 86400) {
        return Math.floor(seconds / 86400) + "d";
    }
    if (seconds >= 3600) {
        return Math.floor(seconds / 3600) + "h";
    }
    return Math.max(1, Math.floor(seconds / 60)) + "m";
}

// 창 길이(초). session은 5시간, weekly는 weekly.label(예: "30d")의 일수, 없으면 7일.
var SESSION_SECONDS = 5 * 3600;
var WEEK_SECONDS = 7 * 86400;

function windowSeconds(usage, key) {
    if (key === "session") {
        return SESSION_SECONDS;
    }
    var m = /^(\d+)d$/.exec(weeklyLabel(usage, ""));
    return m ? Number(m[1]) * 86400 : WEEK_SECONDS;
}

// 균등 사용 기준선: 창 시간이 지난 비율만큼 썼다면 지금 몇 %인가 (표시 방향 반영).
// 기준선을 그릴 수 없으면 -1.
function paceDisplay(resetsAt, windowSec, nowSec, direction) {
    var reset = num(resetsAt, 0);
    var remaining = reset - num(nowSec, 0);
    if (reset <= 0 || windowSec <= 0 || remaining <= 0 || remaining > windowSec) {
        return -1;
    }
    return displayValue((1 - remaining / windowSec) * 100, direction);
}

function windowPace(usage, key, direction, nowSec, loading) {
    if (usageLine(usage, key, direction, nowSec, loading).indexOf("%") < 0) {
        return -1;
    }
    var w = section(usage, key);
    return paceDisplay(w ? w.resets_at : 0, windowSeconds(usage, key), nowSec, direction);
}

// 모델별 한도는 주간(7일) 창입니다.
function modelPace(usage, modelId, direction, nowSec, loading) {
    if (modelUsageLine(usage, modelId, direction, nowSec, loading).indexOf("%") < 0) {
        return -1;
    }
    var m = findModel(usage, modelId);
    return paceDisplay(m ? m.resets_at : 0, WEEK_SECONDS, nowSec, direction);
}

// 창(session/weekly)의 남은 시간. 값이 `12%`로 보일 때만 쓰고("--", "!"이면 ""), reset 시각이 없어도 "".
function windowResetShort(usage, key, direction, nowSec, loading) {
    if (usageLine(usage, key, direction, nowSec, loading).indexOf("%") < 0) {
        return "";
    }
    var w = section(usage, key);
    var reset = w ? num(w.resets_at, 0) : 0;
    return reset > 0 ? resetShort(reset - num(nowSec, 0)) : "";
}

// usage_line에서 남은 시간을 뺀 값 부분 ("12% · 4d" → "12%"; "--", "!"는 그대로).
function lineValue(line) {
    return String(line).split(" · ")[0];
}

// 원본 format_usage_line (`{<provider>.<window>.display:usage_line}`).
// key: "session" | "weekly"
function usageLine(usage, key, direction, nowSec, loading, overrides) {
    var state = pollState(usage, loading);
    if (state.loading) {
        return "--";
    }
    var available = providerAvailable(usage);
    if (state.hasError || (state.pollOk && !available)) {
        return "!";
    }
    var w = section(usage, key);
    return formatLine(windowDisplay(usage, key, direction), w ? w.resets_at : 0, nowSec, overrides);
}

// 모델별 주간 한도 (원본 `<provider>.model.<id>.display:usage_line`, dynamic limit).
function modelUsageLine(usage, modelId, direction, nowSec, loading, overrides) {
    var state = pollState(usage, loading);
    if (state.loading) {
        return "--";
    }
    var available = providerAvailable(usage);
    if (state.hasError || (state.pollOk && !available)) {
        return "!";
    }
    var m = findModel(usage, modelId);
    if (!m || !m.available) {
        return "--";
    }
    return formatLine(displayValue(num(m.percentage, 0), direction), m.resets_at, nowSec, overrides);
}

function creditsBalance(usage) {
    var c = section(usage, "credits");
    if (!c) {
        return 0;
    }
    return num(c.balance, num(c.remaining, 0));
}

// 원본 `${<provider>.credits.balance:0.00}`
function creditsText(usage) {
    return "$" + creditsBalance(usage).toFixed(2);
}

function creditsDisplay(usage, direction) {
    return displayValue(windowPercentage(usage, "credits"), direction);
}

// 원본 headline: credits가 있으면 credits.percentage, 없으면 max(5h, 7d).
function headlinePercentage(usage) {
    if (creditsAvailable(usage)) {
        return windowPercentage(usage, "credits");
    }
    return Math.max(windowPercentage(usage, "session"), windowPercentage(usage, "weekly"));
}

// 배지 글꼴 크기 (64px 아이콘 기준 50/42/30을 비율로).
var BADGE_FONT_ONE = 50 / 64;
var BADGE_FONT_TWO = 42 / 64;
var BADGE_FONT_THREE = 30 / 64;

// 배지 숫자와 글꼴 크기 (원본 tray icon의 one/two/three-digit, credit 요소).
// 반환: { text, ratio, big }  big = 3자리 이상(credits 표기에서 글자색이 바뀌는 구간)
function badgeNumber(usage, direction) {
    if (creditsAvailable(usage)) {
        var balance = creditsBalance(usage);
        if (balance < 9.5) {
            return { text: formatInteger(balance), ratio: BADGE_FONT_ONE, big: false };
        }
        if (balance < 99.5) {
            return { text: formatInteger(balance), ratio: BADGE_FONT_TWO, big: false };
        }
        if (balance < 999.5) {
            return { text: formatInteger(balance), ratio: BADGE_FONT_THREE, big: true };
        }
        return { text: (balance / 1000).toFixed(1) + "k", ratio: BADGE_FONT_THREE, big: true };
    }
    var shown = displayValue(headlinePercentage(usage), direction);
    var ratio = shown < 9.5 ? BADGE_FONT_ONE : (shown < 99.5 ? BADGE_FONT_TWO : BADGE_FONT_THREE);
    return { text: formatInteger(shown), ratio: ratio, big: false };
}

// 원본 <provider>-tray-icon 재현.
// 반환: { rects: [{color, opacity, inset, radius}], text, textColor, fontRatio }
//   rects는 아래에서 위 순서로 그리는 사각형. inset/radius는 64px 아이콘 기준 px.
//   text가 ""이면 숫자 없이 사각형만 그립니다 (로딩/오류/데이터 없음).
function badgeState(usage, loading, direction, providerId) {
    var style = providerInfo(providerId).badge || neutralBadge(providerId);
    var headline = headlinePercentage(usage);
    var state = pollState(usage, loading);
    var hasNumber = state.pollOk && providerAvailable(usage);
    var number = hasNumber ? badgeNumber(usage, direction) : null;
    var rects = [];
    var textColor = style.text || "#FFFFFF";

    if (style.style === "steps") {
        var session = windowPercentage(usage, "session");
        rects.push({ color: style.base, opacity: 1, inset: 0, radius: style.radius });
        var steps = style.steps || [];
        for (var i = 0; i < steps.length; ++i) {
            var step = steps[i];
            var visible = headline > step.start;
            rects.push({
                color: step.color,
                opacity: visible ? clamp((session - step.start) / step.span, 0, 1) : 0,
                inset: 0,
                radius: style.radius
            });
        }
    } else {
        // outline: 평소에는 outer 테두리 + fill 안쪽 + text 색 숫자,
        // highAt 이상이면 fill 테두리 + outer 안쪽 + fill 색 숫자.
        var high = headline >= style.highAt;
        rects.push({ color: high ? style.fill : style.outer, opacity: 1, inset: 0, radius: style.radius });
        rects.push({ color: high ? style.outer : style.fill, opacity: 1, inset: 3, radius: style.innerRadius });
        if (number && creditsAvailable(usage)) {
            // 원본: credits 1~2자리는 text 색, 3자리 이상은 fill 색.
            textColor = number.big ? style.fill : style.text;
        } else {
            textColor = high ? style.fill : style.text;
        }
    }

    if (number) {
        return { rects: rects, text: number.text, textColor: textColor, fontRatio: number.ratio };
    }
    var placeholder = style.placeholder || "";
    return { rects: rects, text: placeholder, textColor: style.text || "#FFFFFF", fontRatio: BADGE_FONT_ONE };
}

// 상대 휘도(0..1) 기준으로 어두운 배경인지 판단합니다. r,g,b는 0..1.
function isDarkColor(r, g, b) {
    var luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    return luminance < 0.5;
}

function palette(dark) {
    return dark ? DARK_PALETTE : LIGHT_PALETTE;
}

// 막대 한 칸의 기하 (원본 SegmentLayout): gap은 반올림, 칸 폭은 내림.
// 반환: { count, segment, gap, extent } (gap 0이면 연속 막대: segment = extent)
function segmentLayout(extent, count, gap) {
    extent = Math.max(0, Math.floor(extent));
    count = Math.max(1, Math.floor(count));
    if (count <= 1 || extent <= 1) {
        return { count: 1, segment: extent, gap: 0, extent: extent };
    }
    count = Math.min(count, extent);
    var g = Math.round(Math.max(0, gap));
    g = Math.min(g, Math.floor((extent - count) / (count - 1)));
    if (g === 0) {
        return { count: 1, segment: extent, gap: 0, extent: extent };
    }
    var segment = Math.floor((extent - g * (count - 1)) / count);
    return { count: count, segment: segment, gap: g, extent: segment * count + g * (count - 1) };
}

// 원본 draw_progress: 채움은 막대 전체 길이 기준 픽셀 단위로 진행하고 칸 사이 gap에서는 보이지 않습니다.
// index번째 칸에서 채워진 폭(px)을 돌려줍니다.
function segmentFillWidth(layout, index, value) {
    var amount = clamp(num(value, 0) / 100, 0, 1);
    var filled = Math.floor(amount * layout.extent + 1e-9);
    var x = index * (layout.segment + layout.gap);
    return clamp(filled - x, 0, layout.segment);
}
