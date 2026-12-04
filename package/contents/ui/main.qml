/*
    SPDX-License-Identifier: MIT
    AI Usage Monitor. UI ported from Claude-Code-Usage-Monitor
    (Copyright (c) 2026 Code Zeno Pty Ltd).

    Root item: runs the backend for the enabled providers, keeps the last
    schema 2 JSON in `snapshot`, and owns the timers, tooltip and context menu.
    Provider specific data (names, colours, URLs) comes from format.js PROVIDERS.
*/

import QtQuick
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasma5support as P5Support

import "../code/format.js" as Format

PlasmoidItem {
    id: root

    // ---- Public interface (docs/DESIGN.md) ----
    property var snapshot: null
    // Enabled providers present in the snapshot, in the configured order.
    readonly property var providers: {
        var snap = root.snapshot
        if (!snap || !Array.isArray(snap.providers))
            return []
        var out = []
        for (var i = 0; i < root.enabledIds.length; i++) {
            var p = root.provider(root.enabledIds[i])
            if (p)
                out.push(p)
        }
        return out
    }
    property bool loading: true
    property real nowSec: Date.now() / 1000

    function provider(id) {
        var snap = root.snapshot
        if (!snap || !Array.isArray(snap.providers))
            return null
        for (var i = 0; i < snap.providers.length; i++) {
            if (snap.providers[i] && snap.providers[i].id === id)
                return snap.providers[i]
        }
        return null
    }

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
        var cmd = root.backendCommand + " poll"
        for (var i = 0; i < root.enabledIds.length; i++)
            cmd += " --provider " + root.shQuote(root.enabledIds[i])
        if (force)
            cmd += " --force"
        root.currentCommand = cmd
        backend.connectSource(cmd)
    }

    // ---- Configuration ----
    // Provider ids from the settings: trimmed, without duplicates, never empty.
    readonly property var enabledIds: {
        var raw = Plasmoid.configuration.enabledProviders
        var out = []
        if (raw) {
            for (var i = 0; i < raw.length; i++) {
                var id = String(raw[i]).trim()
                if (id !== "" && out.indexOf(id) < 0)
                    out.push(id)
            }
        }
        return out.length > 0 ? out : Format.defaultProviderIds()
    }

    // ---- Internal state ----
    property bool busy: false
    property bool forcePending: false
    property bool refreshPending: false
    property string currentCommand: ""
    property real lastTickMs: Date.now()

    readonly property int pollMinutes: Math.max(1, Math.min(60, Plasmoid.configuration.pollIntervalMinutes || 15))
    readonly property bool showRemaining: Plasmoid.configuration.usageDirection === "remaining"

    // The executable engine runs the command through /bin/sh, so $HOME expands.
    readonly property string backendCommand: {
        var p = String(Plasmoid.configuration.backendPath || "").trim()
        if (p === "")
            return "\"$HOME/.local/bin/ai-usage-backend\""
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

    function providerName(id) {
        return Format.providerName(id, root.provider(id))
    }

    function usagePageUrl(id) {
        return Format.providerInfo(id).usageUrl || ""
    }

    // Percentage in the configured direction (the backend always sends "used").
    // Delegates to format.js so the popup and tooltip match the panel.
    function shownPercent(p) {
        return Format.displayValue(p, root.showRemaining ? "remaining" : "used")
    }

    // Original reset_countdown(): two units at most ("3d 4h", "1h 23m", "12m", "40s", "now").
    function countdownText(resetsAt) {
        if (resetsAt === null || resetsAt === undefined)
            return ""
        return Format.resetCountdown(resetsAt, root.nowSec)
    }

    function errorTitle(error, name) {
        var kind = error && error.kind ? error.kind : "unexpected"
        switch (kind) {
        case "no_credentials":
            return i18n("%1 credentials not found", name)
        case "token_expired":
        case "auth":
            return i18n("%1 authentication error", name)
        case "rate_limited":
            return i18n("Usage API rate limited")
        case "network":
            return i18n("Network error")
        case "http":
            return error.status ? i18n("Usage API error (HTTP %1)", error.status) : i18n("Usage API error")
        case "unknown_provider":
            return i18n("%1 is not supported by the backend", name)
        default:
            return i18n("Unexpected error")
        }
    }

    function errorHint(error, id) {
        var kind = error && error.kind ? error.kind : "unexpected"
        switch (kind) {
        case "no_credentials":
        case "token_expired":
        case "auth": {
            var hint = Format.providerInfo(id).loginHint
            if (hint)
                return hint + " " + i18n("After that, refresh.")
            return i18n("Sign in to %1 again, then refresh.", root.providerName(id))
        }
        case "rate_limited":
            return i18n("Requests are paused until the Retry-After cooldown ends.")
        case "network":
            return i18n("Check the network connection. The widget retries on the next update.")
        case "unknown_provider":
            return i18n("Update the backend or turn this provider off in the settings.")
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

        if (parsed && typeof parsed === "object" && parsed.schema === 2 && Array.isArray(parsed.providers)) {
            root.snapshot = parsed
        } else {
            var message
            if (exitCode === 127)
                message = i18n("Backend not found. Run scripts/install.sh or set the backend path in the settings.")
            else if (parsed)
                message = i18n("Unsupported backend output (schema %1).", parsed.schema)
            else
                message = String(stderr).trim() || i18n("The backend returned no usable output (exit code %1).", exitCode)
            root.snapshot = root.failure("unexpected", message)
        }
        root.finishPoll()
    }

    // Schema 2 snapshot with an error object for every enabled provider.
    // Each keeps its last known data as stale.
    function failure(kind, message) {
        var now = Math.floor(Date.now() / 1000)
        var list = []
        for (var i = 0; i < root.enabledIds.length; i++)
            list.push(root.providerFailure(root.enabledIds[i], kind, message))
        return { schema: 2, now: now, providers: list }
    }

    function providerFailure(id, kind, message) {
        var prev = root.provider(id)
        var keep = root.hasData(prev)
        return {
            id: id,
            name: root.providerName(id),
            ok: false,
            stale: keep,
            fetched_at: keep ? prev.fetched_at : null,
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
            root.refreshPending = false
            Qt.callLater(root.refresh, true)
        } else if (root.refreshPending) {
            root.refreshPending = false
            Qt.callLater(root.refresh, false)
        }
    }

    // A hung backend (for example while a provider CLI refreshes its token)
    // must not block polling forever.
    Timer {
        id: watchdog
        interval: 180000
        running: root.busy
        onTriggered: {
            if (root.currentCommand !== "")
                backend.disconnectSource(root.currentCommand)
            root.snapshot = root.failure("unexpected", i18n("The backend did not answer within 3 minutes."))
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
        // A poll that is already running asks for the old provider list,
        // so a change during a poll queues one more.
        function onEnabledProvidersChanged() {
            if (root.busy)
                root.refreshPending = true
            else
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

    // ---- Tooltip (original widget_tooltip.rs / tray_summary.rs), one block per provider ----
    toolTipMainText: i18n("AI Usage Monitor")
    toolTipTextFormat: Text.PlainText
    toolTipSubText: {
        if (!root.snapshot)
            return root.loading ? i18n("Loading…") : ""
        var lines = []
        var s5 = i18nc("5-hour session window", "5h")
        var s7 = i18nc("7-day weekly window", "7d")
        for (var n = 0; n < root.enabledIds.length; n++) {
            var id = root.enabledIds[n]
            var u = root.provider(id)
            if (!u)
                continue
            var name = root.providerName(id)
            if (!u.ok && u.error) {
                var title = root.errorTitle(u.error, name)
                var line = title.indexOf(name) === 0 ? title : name + ": " + title
                if (u.error.message)
                    line += " (" + u.error.message + ")"
                lines.push(line)
            }
            if (root.hasData(u)) {
                var w = Format.weeklyLabel(u, s7)
                if (u.session && u.session.available)
                    lines.push(name + " " + s5 + ": " + root.windowText(u.session) + " | " + w + ": " + root.windowText(u.weekly))
                else
                    lines.push(name + " " + w + ": " + root.windowText(u.weekly))
                var models = Array.isArray(u.models) ? u.models : []
                for (var i = 0; i < models.length; i++) {
                    if (models[i].available)
                        lines.push((models[i].label || models[i].id) + ": " + root.windowText(models[i]))
                }
                if (u.credits && u.credits.available)
                    lines.push(i18n("Credits: $%1", Number(u.credits.balance || 0).toFixed(2)))
                if (u.stale)
                    lines.push(i18n("%1: showing cached data", name))
            }
            if (u.cooldown_until && u.cooldown_until > root.nowSec)
                lines.push(i18n("%1: next request in %2", name, root.countdownText(u.cooldown_until)))
        }
        return lines.join("\n")
    }

    // ---- Context menu (original classic context menu, Plasma equivalents) ----
    PlasmaCore.ActionGroup {
        id: frequencyGroup
    }

    // "Open <provider> usage page", one per enabled provider that has a page.
    readonly property var usagePageIds: root.enabledIds.filter(function (id) {
        return root.usagePageUrl(id) !== ""
    })
    property var usagePageActions: []

    function collectUsagePageActions() {
        var list = []
        for (var i = 0; i < usagePageInstantiator.count; i++) {
            var action = usagePageInstantiator.objectAt(i)
            if (action)
                list.push(action)
        }
        root.usagePageActions = list
    }

    Instantiator {
        id: usagePageInstantiator
        model: root.usagePageIds
        delegate: PlasmaCore.Action {
            required property var modelData
            text: i18n("Open %1 usage page", root.providerName(modelData))
            icon.name: "internet-services"
            onTriggered: Qt.openUrlExternally(root.usagePageUrl(modelData))
        }
        onObjectAdded: Qt.callLater(root.collectUsagePageActions)
        onObjectRemoved: Qt.callLater(root.collectUsagePageActions)
    }

    PlasmaCore.Action {
        id: refreshAction
        text: i18n("Refresh now")
        icon.name: "view-refresh"
        onTriggered: root.refresh(true)
    }
    PlasmaCore.Action {
        id: separator1
        isSeparator: true
    }
    PlasmaCore.Action {
        id: every1Action
        text: i18n("Update every minute")
        checkable: true
        checked: root.pollMinutes === 1
        actionGroup: frequencyGroup
        onTriggered: Plasmoid.configuration.pollIntervalMinutes = 1
    }
    PlasmaCore.Action {
        id: every5Action
        text: i18n("Update every 5 minutes")
        checkable: true
        checked: root.pollMinutes === 5
        actionGroup: frequencyGroup
        onTriggered: Plasmoid.configuration.pollIntervalMinutes = 5
    }
    PlasmaCore.Action {
        id: every15Action
        text: i18n("Update every 15 minutes")
        checkable: true
        checked: root.pollMinutes === 15
        actionGroup: frequencyGroup
        onTriggered: Plasmoid.configuration.pollIntervalMinutes = 15
    }
    PlasmaCore.Action {
        id: every60Action
        text: i18n("Update every hour")
        checkable: true
        checked: root.pollMinutes === 60
        actionGroup: frequencyGroup
        onTriggered: Plasmoid.configuration.pollIntervalMinutes = 60
    }
    PlasmaCore.Action {
        id: separator2
        isSeparator: true
    }
    PlasmaCore.Action {
        id: remainingAction
        text: i18n("Show remaining usage")
        checkable: true
        checked: root.showRemaining
        onTriggered: Plasmoid.configuration.usageDirection = root.showRemaining ? "used" : "remaining"
    }

    Plasmoid.contextualActions: [refreshAction].concat(root.usagePageActions, [
        separator1, every1Action, every5Action, every15Action, every60Action,
        separator2, remainingAction
    ])
}
