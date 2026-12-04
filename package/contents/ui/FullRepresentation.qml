/*
    SPDX-License-Identifier: MIT
    Popup with the details of every limit, one section per enabled provider.
    Reads root.enabledIds / root.provider(id) / root.nowSec.
*/

import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasmoid

PlasmaExtras.Representation {
    id: full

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
                text: i18n("AI Usage Monitor")
                elide: Text.ElideRight
            }
            PlasmaComponents.BusyIndicator {
                Layout.preferredWidth: Kirigami.Units.iconSizes.smallMedium
                Layout.preferredHeight: Kirigami.Units.iconSizes.smallMedium
                running: root.loading
                visible: root.loading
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

    // One provider: heading with the usage page button, messages, limits, credits, last update.
    component ProviderSection: ColumnLayout {
        id: prov
        property string providerId
        readonly property var u: root.provider(providerId)
        readonly property string name: root.providerName(providerId)
        readonly property string pageUrl: root.usagePageUrl(providerId)
        readonly property bool hasError: !!u && !u.ok && !!u.error
        readonly property bool inCooldown: !!u && !!u.cooldown_until && u.cooldown_until > root.nowSec
        readonly property var models: u && Array.isArray(u.models) ? u.models : []

        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Heading {
                Layout.fillWidth: true
                level: 4
                text: prov.name
                elide: Text.ElideRight
            }
            PlasmaComponents.ToolButton {
                visible: prov.pageUrl !== ""
                icon.name: "internet-services"
                display: PlasmaComponents.AbstractButton.IconOnly
                text: i18n("Open %1 usage page", prov.name)
                onClicked: Qt.openUrlExternally(prov.pageUrl)
                PlasmaComponents.ToolTip.text: text
                PlasmaComponents.ToolTip.visible: hovered
                PlasmaComponents.ToolTip.delay: Kirigami.Units.toolTipDelay
            }
        }

        Kirigami.InlineMessage {
            Layout.fillWidth: true
            visible: prov.hasError
            type: prov.u && prov.u.stale ? Kirigami.MessageType.Warning : Kirigami.MessageType.Error
            text: {
                if (!prov.hasError)
                    return ""
                var parts = [root.errorTitle(prov.u.error, prov.name)]
                if (prov.u.error.message)
                    parts.push(prov.u.error.message)
                var hint = root.errorHint(prov.u.error, prov.providerId)
                if (hint)
                    parts.push(hint)
                return parts.join("\n")
            }
        }

        Kirigami.InlineMessage {
            Layout.fillWidth: true
            visible: prov.inCooldown
            type: Kirigami.MessageType.Information
            text: visible ? i18n("The usage API asked to wait (Retry-After). Next request in %1.", root.countdownText(prov.u.cooldown_until)) : ""
        }

        Kirigami.InlineMessage {
            Layout.fillWidth: true
            visible: !!prov.u && !!prov.u.stale && !prov.hasError
            type: Kirigami.MessageType.Warning
            text: i18n("Showing cached data.")
        }

        PlasmaComponents.Label {
            Layout.fillWidth: true
            visible: !root.hasData(prov.u) && !prov.hasError
            text: root.loading ? i18n("Loading usage…") : i18n("No usage data yet")
            opacity: 0.7
            wrapMode: Text.Wrap
        }

        LimitSection {
            visible: !!prov.u && !!prov.u.session && prov.u.session.available
            title: i18n("Session (5 hours)")
            limit: prov.u ? prov.u.session : null
        }

        LimitSection {
            visible: !!prov.u && !!prov.u.weekly && prov.u.weekly.available
            title: prov.u && prov.u.weekly && prov.u.weekly.label
                ? i18n("Limit (%1)", prov.u.weekly.label) : i18n("Weekly (7 days)")
            limit: prov.u ? prov.u.weekly : null
        }

        Repeater {
            model: prov.models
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
            readonly property var credits: prov.u && prov.u.credits ? prov.u.credits : null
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

        PlasmaComponents.Label {
            Layout.fillWidth: true
            visible: !!prov.u && !!prov.u.fetched_at
            text: visible ? i18n("Last updated: %1 (%2)", full.absoluteTime(prov.u.fetched_at), full.agoText(prov.u.fetched_at)) : ""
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

            PlasmaExtras.PlaceholderMessage {
                Layout.fillWidth: true
                visible: !root.snapshot
                iconName: "utilities-system-monitor"
                text: root.loading ? i18n("Loading usage…") : i18n("No usage data yet")
            }

            Repeater {
                model: root.snapshot ? root.enabledIds : []

                delegate: ColumnLayout {
                    id: entry
                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    spacing: Kirigami.Units.largeSpacing

                    Kirigami.Separator {
                        Layout.fillWidth: true
                        visible: entry.index > 0
                    }

                    ProviderSection {
                        providerId: entry.modelData
                    }
                }
            }
        }
    }
}
