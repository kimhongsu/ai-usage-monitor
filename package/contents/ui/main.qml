/*
    SPDX-License-Identifier: MIT
    Plasma 6 port of Claude-Code-Usage-Monitor (Copyright (c) 2026 Code Zeno Pty Ltd).

    Root item: runs the backend, keeps the last JSON (schema 1) in `usage`,
    and owns the timers, tooltip and context menu actions.
*/

import QtQuick
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support

PlasmoidItem {
    id: root

    // ---- Public interface (docs/DESIGN.md) ----
    property var usage: null
    property bool loading: true
    property real nowSec: Date.now() / 1000

    function refresh(force) {
        if (root.busy) {
            // Timer ticks are dropped while a poll runs. A manual refresh is
            // remembered and runs right after the current one finishes.
            if (force)
                root.forcePending = true
            return
        }
        root.busy = true
        root.loading = true
        root.currentCommand = root.backendCommand + (force ? " poll --force" : " poll")
        backend.connectSource(root.currentCommand)
    }

    // ---- Internal state ----
    property bool busy: false
    property bool forcePending: false
    property string currentCommand: ""
    property real lastTickMs: Date.now()

    readonly property int pollMinutes: Math.max(1, Math.min(60, Plasmoid.configuration.pollIntervalMinutes || 15))
    readonly property bool showRemaining: Plasmoid.configuration.usageDirection === "remaining"
    readonly property string usagePageUrl: "https://claude.ai/settings/usage"

    // The executable engine runs the command through /bin/sh, so $HOME expands.
    readonly property string backendCommand: {
        var p = String(Plasmoid.configuration.backendPath || "").trim()
        if (p === "")
            return "\"$HOME/.local/bin/claude-usage-backend\""
        return shQuotePath(p)
    }

    function shQuote(s) {
        return "'" + String(s).replace(/'/g, "'\\''") + "'"
    }

    // Single quotes would keep a leading ~ literal, so it becomes "$HOME".
    function shQuotePath(p) {
        if (p === "~")
            return "\"$HOME\""
        if (p.indexOf("~/") === 0)
            return "\"$HOME\"" + shQuote(p.substring(1))
        return shQuote(p)
    }

    // ---- Shared helpers (popup and tooltip) ----

    // Percentage in the configured direction (the backend always sends "used").
    function shownPercent(p) {
        var v = Number(p) || 0
        v = Math.max(0, Math.min(100, v))
        return root.showRemaining ? 100 - v : v
    }

    // Original reset_countdown(): two units at most ("3d 4h", "1h 23m", "12m", "40s", "now").
    function countdownText(resetsAt) {
        if (resetsAt === null || resetsAt === undefined)
            return ""
        var seconds = Math.max(0, Math.floor(Number(resetsAt) - root.nowSec))
        var days = Math.floor(seconds / 86400)
        var hours = Math.floor((seconds % 86400) / 3600)
        var minutes = Math.floor((seconds % 3600) / 60)
        if (days > 0)
            return i18nc("countdown: days and hours", "%1d %2h", days, hours)
        if (hours > 0)
            return i18nc("countdown: hours and minutes", "%1h %2m", hours, minutes)
        if (minutes > 0)
            return i18nc("countdown: minutes", "%1m", minutes)
        if (seconds > 0)
            return i18nc("countdown: seconds", "%1s", seconds)
        return i18nc("countdown: reset time reached", "now")
    }

    function errorTitle(error) {
        var kind = error && error.kind ? error.kind : "unexpected"
        switch (kind) {
        case "no_credentials":
            return i18n("Claude Code credentials not found")
        case "token_expired":
        case "auth":
            return i18n("Claude Code Auth Error")
        case "rate_limited":
            return i18n("Usage API rate limited")
        case "network":
            return i18n("Network error")
        case "http":
            return error.status ? i18n("Usage API error (HTTP %1)", error.status) : i18n("Usage API error")
        default:
            return i18n("Unexpected error")
        }
    }

    function errorHint(error) {
        var kind = error && error.kind ? error.kind : "unexpected"
        switch (kind) {
        case "no_credentials":
        case "token_expired":
        case "auth":
            return i18n("Run 'claude' in a terminal, then use '/login' and follow the prompts. After that, refresh.")
        case "rate_limited":
            return i18n("Requests are paused until the Retry-After cooldown ends.")
        case "network":
            return i18n("Check the network connection. The widget retries on the next update.")
        default:
            return ""
        }
    }

    function hasData(u) {
        return !!u && ((u.session && u.session.available) || (u.weekly && u.weekly.available)
                       || (u.credits && u.credits.available)
                       || (Array.isArray(u.models) && u.models.length > 0))
    }

    // Original tooltip window_text(): "40.0% (1h 23m)" or "--".
    function windowText(section) {
        if (!section || !section.available)
            return "--"
        var text = root.shownPercent(section.percentage).toFixed(1) + "%"
        var countdown = root.countdownText(section.resets_at)
        return countdown !== "" ? text + " (" + countdown + ")" : text
    }

    // ---- Backend process ----
    P5Support.DataSource {
        id: backend
        engine: "executable"
        connectedSources: []

        onNewData: function(sourceName, data) {
            disconnectSource(sourceName)
            if (sourceName !== root.currentCommand)
                return
            root.handleOutput(data["exit code"], data["stdout"] || "", data["stderr"] || "")
        }
    }

    function handleOutput(exitCode, stdout, stderr) {
        var parsed = null
        var lines = String(stdout).split("\n")
        for (var i = lines.length - 1; i >= 0 && parsed === null; i--) {
            var line = lines[i].trim()
            if (line.charAt(0) !== "{")
                continue
            try {
                parsed = JSON.parse(line)
            } catch (e) {
                parsed = null
            }
        }

        if (parsed && typeof parsed === "object" && parsed.schema === 1) {
            root.usage = parsed
        } else {
            var message
            if (exitCode === 127)
                message = i18n("Backend not found. Run scripts/install.sh or set the backend path in the settings.")
            else if (parsed)
                message = i18n("Unsupported backend output (schema %1).", parsed.schema)
            else
                message = String(stderr).trim() || i18n("The backend returned no usable output (exit code %1).", exitCode)
            root.usage = root.failure("unexpected", message)
        }
        root.finishPoll()
    }

    // Error object in the schema 1 shape. Keeps the last known data as stale.
    function failure(kind, message) {
        var prev = root.usage
        var keep = root.hasData(prev)
        return {
            schema: 1,
            ok: false,
            stale: keep,
            fetched_at: keep ? prev.fetched_at : null,
            now: Math.floor(Date.now() / 1000),
            cooldown_until: prev ? prev.cooldown_until || null : null,
            error: { kind: kind, message: message, status: null },
            session: keep && prev.session ? prev.session : { available: false },
            weekly: keep && prev.weekly ? prev.weekly : { available: false },
            credits: keep && prev.credits ? prev.credits : { available: false },
            models: keep && Array.isArray(prev.models) ? prev.models : [],
            source: prev ? prev.source || "" : ""
        }
    }

    function finishPoll() {
        root.busy = false
        root.loading = false
        root.currentCommand = ""
        root.nowSec = Date.now() / 1000
        if (root.forcePending) {
            root.forcePending = false
            Qt.callLater(root.refresh, true)
        }
    }

    // A hung backend (for example while `claude -p .` refreshes the token)
    // must not block polling forever.
    Timer {
        id: watchdog
        interval: 180000
        running: root.busy
        onTriggered: {
            if (root.currentCommand !== "")
                backend.disconnectSource(root.currentCommand)
            root.usage = root.failure("unexpected", i18n("The backend did not answer within 3 minutes."))
            root.finishPoll()
        }
    }

    // ---- Timers ----
    Timer {
        id: pollTimer
        interval: root.pollMinutes * 60000
        running: true
        repeat: true
        onTriggered: root.refresh(false)
    }

    // Countdown clock. A long gap between ticks means the system slept.
    Timer {
        interval: 30000
        running: true
        repeat: true
        onTriggered: {
            var now = Date.now()
            var gap = now - root.lastTickMs
            root.lastTickMs = now
            root.nowSec = now / 1000
            if (gap > 90000 || gap < 0)
                resumeTimer.restart()
        }
    }

    // After resume the network needs a moment before the next poll.
    Timer {
        id: resumeTimer
        interval: 5000
        onTriggered: {
            pollTimer.restart()
            root.refresh(false)
        }
    }

    Connections {
        target: Plasmoid.configuration
        function onBackendPathChanged() {
            root.refresh(false)
        }
    }

    onExpandedChanged: {
        if (expanded)
            root.nowSec = Date.now() / 1000
    }

    Component.onCompleted: root.refresh(false)

    // ---- Representations ----
    preferredRepresentation: compactRepresentation
    compactRepresentation: CompactRepresentation {}
    fullRepresentation: FullRepresentation {}

    Plasmoid.icon: "utilities-system-monitor"

    // ---- Tooltip (original widget_tooltip.rs / tray_summary.rs) ----
    toolTipMainText: i18n("Claude Code Usage Monitor")
    toolTipTextFormat: Text.PlainText
    toolTipSubText: {
        var u = root.usage
        if (!u)
            return root.loading ? i18n("Loading…") : ""
        var lines = []
        if (!u.ok && u.error) {
            var line = i18n("Claude Code: %1", root.errorTitle(u.error))
            if (u.error.message)
                line += " (" + u.error.message + ")"
            lines.push(line)
        }
        if (root.hasData(u)) {
            var label = i18n("Claude Code")
            var s5 = i18nc("5-hour session window", "5h")
            var s7 = i18nc("7-day weekly window", "7d")
            if (u.session && u.session.available)
                lines.push(label + " " + s5 + ": " + root.windowText(u.session) + " | " + s7 + ": " + root.windowText(u.weekly))
            else
                lines.push(label + " " + s7 + ": " + root.windowText(u.weekly))
            var models = Array.isArray(u.models) ? u.models : []
            for (var i = 0; i < models.length; i++) {
                if (models[i].available)
                    lines.push((models[i].label || models[i].id) + ": " + root.windowText(models[i]))
            }
            if (u.credits && u.credits.available)
                lines.push(i18n("Credits: $%1", Number(u.credits.balance || 0).toFixed(2)))
            if (u.stale)
                lines.push(i18n("Showing cached data"))
        }
        if (u.cooldown_until && u.cooldown_until > root.nowSec)
            lines.push(i18n("Next request in %1", root.countdownText(u.cooldown_until)))
        return lines.join("\n")
    }

    // ---- Context menu (original classic context menu, Plasma equivalents) ----
    PlasmaCore.ActionGroup {
        id: frequencyGroup
    }

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: i18n("Refresh now")
            icon.name: "view-refresh"
            onTriggered: root.refresh(true)
        },
        PlasmaCore.Action {
            text: i18n("Open Claude usage page")
            icon.name: "internet-services"
            onTriggered: Qt.openUrlExternally(root.usagePageUrl)
        },
        PlasmaCore.Action {
            isSeparator: true
        },
        PlasmaCore.Action {
            text: i18n("Update every minute")
            checkable: true
            checked: root.pollMinutes === 1
            actionGroup: frequencyGroup
            onTriggered: Plasmoid.configuration.pollIntervalMinutes = 1
        },
        PlasmaCore.Action {
            text: i18n("Update every 5 minutes")
            checkable: true
            checked: root.pollMinutes === 5
            actionGroup: frequencyGroup
            onTriggered: Plasmoid.configuration.pollIntervalMinutes = 5
        },
        PlasmaCore.Action {
            text: i18n("Update every 15 minutes")
            checkable: true
            checked: root.pollMinutes === 15
            actionGroup: frequencyGroup
            onTriggered: Plasmoid.configuration.pollIntervalMinutes = 15
        },
        PlasmaCore.Action {
            text: i18n("Update every hour")
            checkable: true
            checked: root.pollMinutes === 60
            actionGroup: frequencyGroup
            onTriggered: Plasmoid.configuration.pollIntervalMinutes = 60
        },
        PlasmaCore.Action {
            isSeparator: true
        },
        PlasmaCore.Action {
            text: i18n("Show remaining usage")
            checkable: true
            checked: root.showRemaining
            onTriggered: Plasmoid.configuration.usageDirection = root.showRemaining ? "used" : "remaining"
        }
    ]
}
