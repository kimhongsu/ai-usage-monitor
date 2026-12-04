/*
    SPDX-License-Identifier: MIT
    Popup with the details of every limit. Reads root.usage / root.nowSec.
*/

import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasmoid

PlasmaExtras.Representation {
    id: full

    readonly property var u: root.usage
    readonly property bool hasError: !!u && !u.ok && !!u.error
    readonly property bool inCooldown: !!u && !!u.cooldown_until && u.cooldown_until > root.nowSec
    readonly property var models: u && Array.isArray(u.models) ? u.models : []
    readonly property string directionWord: root.showRemaining ? i18nc("percentage of a limit", "left") : i18nc("percentage of a limit", "used")

    Layout.minimumWidth: Kirigami.Units.gridUnit * 18
    Layout.preferredWidth: Kirigami.Units.gridUnit * 22
    Layout.minimumHeight: Kirigami.Units.gridUnit * 12
    Layout.preferredHeight: content.implicitHeight + header.implicitHeight + Kirigami.Units.largeSpacing * 3

    function absoluteTime(sec) {
        if (!sec)
            return ""
        var d = new Date(sec * 1000)
        var sameDay = (sec - root.nowSec) < 86400 && d.getDate() === new Date(root.nowSec * 1000).getDate()
        return sameDay ? d.toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
                       : d.toLocaleString(Qt.locale(), Locale.ShortFormat)
    }

    function agoText(sec) {
        if (!sec)
            return ""
        var s = Math.max(0, Math.floor(root.nowSec - sec))
        if (s < 60)
            return i18n("just now")
        if (s < 3600)
            return i18np("%1 minute ago", "%1 minutes ago", Math.floor(s / 60))
        if (s < 86400)
            return i18np("%1 hour ago", "%1 hours ago", Math.floor(s / 3600))
        return i18np("%1 day ago", "%1 days ago", Math.floor(s / 86400))
    }

    header: PlasmaExtras.PlasmoidHeading {
        RowLayout {
            anchors.fill: parent
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Heading {
                Layout.fillWidth: true
                level: 3
                text: i18n("Claude Code Usage")
                elide: Text.ElideRight
            }
            PlasmaComponents.BusyIndicator {
                Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                running: root.loading
                visible: root.loading
            }
            PlasmaComponents.ToolButton {
                icon.name: "internet-services"
                display: PlasmaComponents.AbstractButton.IconOnly
                text: i18n("Open Claude usage page")
                onClicked: Qt.openUrlExternally(root.usagePageUrl)
                PlasmaComponents.ToolTip.text: text
                PlasmaComponents.ToolTip.visible: hovered
                PlasmaComponents.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
            PlasmaComponents.ToolButton {
                icon.name: "view-refresh"
                display: PlasmaComponents.AbstractButton.IconOnly
                text: i18n("Refresh now")
                enabled: !root.busy
                onClicked: root.refresh(true)
                PlasmaComponents.ToolTip.text: text
                PlasmaComponents.ToolTip.visible: hovered
                PlasmaComponents.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
        }
    }

    // One limit: title, percentage, bar, reset countdown and time.
    component LimitSection: ColumnLayout {
        id: section
        property string title
        property var limit: null
        readonly property bool available: !!limit && !!limit.available
        readonly property real shown: available ? root.shownPercent(limit.percentage) : 0

        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        RowLayout {
            Layout.fillWidth: true
            PlasmaComponents.Label {
                Layout.fillWidth: true
                text: section.title
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            PlasmaComponents.Label {
                text: section.available ? i18nc("percent and direction", "%1% %2", section.shown.toFixed(1), full.directionWord) : "--"
            }
        }
        PlasmaComponents.ProgressBar {
            Layout.fillWidth: true
            from: 0
            to: 100
            value: section.shown
            enabled: section.available
        }
        PlasmaComponents.Label {
            Layout.fillWidth: true
            visible: section.available && !!section.limit.resets_at
            text: visible ? i18n("Resets in %1 (%2)", root.countdownText(section.limit.resets_at), full.absoluteTime(section.limit.resets_at)) : ""
            opacity: 0.7
            font: Kirigami.Theme.smallFont
            wrapMode: Text.Wrap
        }
    }

    PlasmaComponents.ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth
        PlasmaComponents.ScrollBar.horizontal.policy: PlasmaComponents.ScrollBar.AlwaysOff

        ColumnLayout {
            id: content
            width: parent.width
            spacing: Kirigami.Units.largeSpacing

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                visible: full.hasError
                type: full.u && full.u.stale ? Kirigami.MessageType.Warning : Kirigami.MessageType.Error
                text: {
                    if (!full.hasError)
                        return ""
                    var parts = [root.errorTitle(full.u.error)]
                    if (full.u.error.message)
                        parts.push(full.u.error.message)
                    var hint = root.errorHint(full.u.error)
                    if (hint)
                        parts.push(hint)
                    return parts.join("\n")
                }
            }

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                visible: full.inCooldown
                type: Kirigami.MessageType.Information
                text: visible ? i18n("The usage API asked to wait (Retry-After). Next request in %1.", root.countdownText(full.u.cooldown_until)) : ""
            }

            Kirigami.InlineMessage {
                Layout.fillWidth: true
                visible: !!full.u && !!full.u.stale && !full.hasError
                type: Kirigami.MessageType.Warning
                text: i18n("Showing cached data.")
            }

            PlasmaExtras.PlaceholderMessage {
                Layout.fillWidth: true
                visible: !root.hasData(full.u) && !full.hasError
                iconName: "utilities-system-monitor"
                text: root.loading ? i18n("Loading usage…") : i18n("No usage data yet")
            }

            LimitSection {
                visible: !!full.u && !!full.u.session && full.u.session.available
                title: i18n("Session (5 hours)")
                limit: full.u ? full.u.session : null
            }

            LimitSection {
                visible: !!full.u && !!full.u.weekly && full.u.weekly.available
                title: i18n("Weekly (7 days)")
                limit: full.u ? full.u.weekly : null
            }

            Repeater {
                model: full.models
                delegate: LimitSection {
                    required property var modelData
                    visible: !!modelData.available
                    title: i18n("Weekly: %1", modelData.label || modelData.id || "")
                    limit: modelData
                }
            }

            // Extra usage credits.
            ColumnLayout {
                id: creditsBox
                readonly property var credits: full.u && full.u.credits ? full.u.credits : null
                Layout.fillWidth: true
                visible: !!credits && credits.available
                spacing: Kirigami.Units.smallSpacing

                RowLayout {
                    Layout.fillWidth: true
                    PlasmaComponents.Label {
                        Layout.fillWidth: true
                        text: i18n("Extra usage credits")
                        font.weight: Font.DemiBold
                    }
                    PlasmaComponents.Label {
                        text: creditsBox.visible ? "$" + Number(creditsBox.credits.balance || 0).toFixed(2) : ""
                    }
                }
                PlasmaComponents.ProgressBar {
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    value: creditsBox.visible ? root.shownPercent(creditsBox.credits.percentage) : 0
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    visible: creditsBox.visible && Number(creditsBox.credits.total || 0) > 0
                    text: visible ? i18n("$%1 remaining of $%2", Number(creditsBox.credits.remaining || 0).toFixed(2), Number(creditsBox.credits.total || 0).toFixed(2)) : ""
                    opacity: 0.7
                    font: Kirigami.Theme.smallFont
                }
            }

            Kirigami.Separator {
                Layout.fillWidth: true
                visible: footer.visible
            }

            PlasmaComponents.Label {
                id: footer
                Layout.fillWidth: true
                visible: !!full.u && !!full.u.fetched_at
                text: visible ? i18n("Last updated: %1 (%2)", full.absoluteTime(full.u.fetched_at), full.agoText(full.u.fetched_at)) : ""
                opacity: 0.7
                font: Kirigami.Theme.smallFont
                wrapMode: Text.Wrap
            }
        }
    }
}
