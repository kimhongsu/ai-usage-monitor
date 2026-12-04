.pragma library

// 원본 Claude-Code-Usage-Monitor(Windows)의 표시 규칙을 옮긴 순수 함수 모음.
//
// - usage_line      : src/theme_engine/theme_expression.rs `format_usage_line`
// - duration_short  : 같은 파일 `format_duration_short` / `format_half_step`
// - reset_countdown : src/window/widget_tooltip.rs `reset_countdown`
// - poll 상태       : src/window.rs `poll_display_state`
// - display/headline: src/theme_engine/theme_data_context.rs `insert_provider`
// - 색상/배지       : src/themes/classic-usage-widget.json (main, claude-tray-icon)
//
// 입력 `usage`는 backend `poll` 출력(schema 1) JSON 객체입니다.

var DEFAULT_STRINGS = {
    sessionWindow: "5h",
    weeklyWindow: "7d",
    now: "now",
    day: "d",
    hour: "h",
    minute: "m",
    second: "s"
};

// 원본 classic-usage-widget 기본 테마 색상 (dark / light)
var DARK_PALETTE = {
    dividerLeft: "#505050",
    dividerRight: "#282828",
    label: "#888888",
    fill: "#D97757",
    track: "#444444",
    value: "#F09A7A",
    credits: "#F5A623",
    modelFill: "#7C6BB0",
    modelValue: "#B5A8E0"
};

var LIGHT_PALETTE = {
    dividerLeft: "#A0A0A0",
    dividerRight: "#E6E6E6",
    label: "#404040",
    fill: "#D97757",
    track: "#AAAAAA",
    value: "#A94F32",
    credits: "#C77700",
    modelFill: "#7C6BB0",
    modelValue: "#5B4B8A"
};

// claude-tray-icon: 배경 위에 단계별 색을 opacity로 겹쳐 그림.
// render 조건은 headline.percentage > start, opacity는 session.percentage 기준
// (원본 테마 그대로의 동작).
var BADGE_BASE = "#D97757";
var BADGE_STEPS = [
    { color: "#D08540", start: 50, span: 20 },
    { color: "#CC8C20", start: 70, span: 15 },
    { color: "#C45020", start: 85, span: 10 },
    { color: "#B82020", start: 95, span: 5 }
];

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

// 원본 `claude.available` (provider 데이터가 있는가)에 해당합니다.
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

// 막대 값 (`claude.session.display` 등).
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

// 원본 format_usage_line (`{claude.<window>.display:usage_line}`).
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

// 모델별 주간 한도 (원본 `claude.model.fable.display:usage_line`, dynamic limit).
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

// 원본 `${claude.credits.balance:0.00}`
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

// 원본 claude-tray-icon 재현.
// 반환: { base, layers: [{color, opacity}], text, fontRatio }
// text가 ""이면 숫자 없이 색 사각형만 그립니다 (로딩/오류/데이터 없음).
function badgeState(usage, loading, direction) {
    var headline = headlinePercentage(usage);
    var session = windowPercentage(usage, "session");
    var layers = [];
    for (var i = 0; i < BADGE_STEPS.length; ++i) {
        var step = BADGE_STEPS[i];
        var visible = headline > step.start;
        layers.push({
            color: step.color,
            opacity: visible ? clamp((session - step.start) / step.span, 0, 1) : 0
        });
    }

    var state = pollState(usage, loading);
    var text = "";
    var ratio = BADGE_FONT_ONE;
    if (state.pollOk && providerAvailable(usage)) {
        if (creditsAvailable(usage)) {
            var balance = creditsBalance(usage);
            if (balance < 9.5) {
                text = formatInteger(balance);
                ratio = BADGE_FONT_ONE;
            } else if (balance < 99.5) {
                text = formatInteger(balance);
                ratio = BADGE_FONT_TWO;
            } else if (balance < 999.5) {
                text = formatInteger(balance);
                ratio = BADGE_FONT_THREE;
            } else {
                text = (balance / 1000).toFixed(1) + "k";
                ratio = BADGE_FONT_THREE;
            }
        } else {
            var shown = displayValue(headline, direction);
            text = formatInteger(shown);
            if (shown < 9.5) {
                ratio = BADGE_FONT_ONE;
            } else if (shown < 99.5) {
                ratio = BADGE_FONT_TWO;
            } else {
                ratio = BADGE_FONT_THREE;
            }
        }
    }
    return { base: BADGE_BASE, layers: layers, text: text, fontRatio: ratio };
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
