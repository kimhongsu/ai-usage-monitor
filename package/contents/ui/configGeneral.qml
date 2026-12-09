/*
    SPDX-License-Identifier: MIT
    General settings (keys in contents/config/main.xml).
*/

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

import "../code/format.js" as Format

KCM.SimpleKCM {
    id: page

    property int cfg_pollIntervalMinutes
    property int cfg_pollIntervalMinutesDefault
    property string cfg_usageDirection
    property string cfg_usageDirectionDefault
    property bool cfg_showBadge
    property bool cfg_showBadgeDefault
    property bool cfg_showDivider
    property bool cfg_showDividerDefault
    property bool cfg_showPanelModel
    property bool cfg_showPanelModelDefault
    property var cfg_enabledProviders: []
    property var cfg_enabledProvidersDefault: []
    property string cfg_backendPath
    property string cfg_backendPathDefault

    // Configured ids as a plain JS array (the config gives a string list).
    // Empty means the defaults, like main.qml.
    function enabledList() {
        var out = []
        var raw = page.cfg_enabledProviders
        if (raw) {
            for (var i = 0; i < raw.length; i++) {
                var id = String(raw[i]).trim()
                if (id !== "" && out.indexOf(id) < 0)
                    out.push(id)
            }
        }
        return out.length > 0 ? out : Format.defaultProviderIds()
    }

    // Known providers first (format.js order), then unknown ids that are in the config.
    readonly property var providerChoices: {
        var ids = Format.knownProviderIds()
        var enabled = page.enabledList()
        for (var i = 0; i < enabled.length; i++) {
            if (ids.indexOf(enabled[i]) < 0)
                ids.push(enabled[i])
        }
        return ids
    }

    // Keeps the order of the ids already enabled and appends a newly checked one.
    function setProviderEnabled(id, on) {
        var list = page.enabledList()
        var at = list.indexOf(id)
        if (on && at < 0)
            list.push(id)
        else if (!on && at >= 0)
            list.splice(at, 1)
        page.cfg_enabledProviders = list
    }

    Kirigami.FormLayout {
        ColumnLayout {
            Kirigami.FormData.label: i18n("Providers:")
            spacing: Kirigami.Units.smallSpacing

            Repeater {
                model: page.providerChoices

                delegate: QQC2.CheckBox {
                    required property var modelData
                    readonly property var info: Format.providerInfo(modelData)
                    readonly property bool isOn: page.enabledList().indexOf(modelData) >= 0
                    readonly property bool lastOne: isOn && page.enabledList().length === 1

                    text: info.supported ? info.name : i18n("%1 (coming soon)", info.name)
                    checked: isOn
                    // An unsupported provider can only be turned off, and at least one stays on.
                    enabled: (info.supported || isOn) && !lastOne
                    onToggled: page.setProviderEnabled(modelData, checked)
                }
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            text: i18n("Each provider gets its own bars and badge in the panel, in the order they were turned on.")
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            opacity: 0.7
        }

        Item {
            Kirigami.FormData.isSection: true
        }

        QQC2.SpinBox {
            id: intervalSpin
            Kirigami.FormData.label: i18n("Update frequency:")
            from: 1
            to: 60
            value: page.cfg_pollIntervalMinutes
            textFromValue: function(value) {
                return i18np("%1 minute", "%1 minutes", value)
            }
            valueFromText: function(text) {
                var n = parseInt(text, 10)
                return isNaN(n) ? page.cfg_pollIntervalMinutes : n
            }
            onValueModified: page.cfg_pollIntervalMinutes = value
        }

        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            text: i18n("When the usage API answers 429, requests pause for its Retry-After time (up to 15 minutes) whatever this value is.")
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            opacity: 0.7
        }

        Item {
            Kirigami.FormData.isSection: true
        }

        QQC2.RadioButton {
            Kirigami.FormData.label: i18n("Usage direction:")
            text: i18n("Used")
            checked: page.cfg_usageDirection !== "remaining"
            onToggled: if (checked) page.cfg_usageDirection = "used"
        }
        QQC2.RadioButton {
            text: i18n("Remaining")
            checked: page.cfg_usageDirection === "remaining"
            onToggled: if (checked) page.cfg_usageDirection = "remaining"
        }

        Item {
            Kirigami.FormData.isSection: true
        }

        QQC2.CheckBox {
            Kirigami.FormData.label: i18n("Panel:")
            text: i18n("Show usage badge")
            checked: page.cfg_showBadge
            onToggled: page.cfg_showBadge = checked
        }
        QQC2.CheckBox {
            text: i18n("Show divider")
            checked: page.cfg_showDivider
            onToggled: page.cfg_showDivider = checked
        }
        QQC2.CheckBox {
            text: i18n("Show Claude Fable usage separately")
            checked: page.cfg_showPanelModel
            onToggled: page.cfg_showPanelModel = checked
        }

        Item {
            Kirigami.FormData.isSection: true
        }

        QQC2.TextField {
            Kirigami.FormData.label: i18n("Backend path:")
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            placeholderText: "~/.local/bin/ai-usage-backend"
            text: page.cfg_backendPath
            onTextEdited: page.cfg_backendPath = text
        }
        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            text: i18n("Leave empty to use $HOME/.local/bin/ai-usage-backend (installed by scripts/install.sh).")
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            opacity: 0.7
        }
    }
}
