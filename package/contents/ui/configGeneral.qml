/*
    SPDX-License-Identifier: MIT
    General settings (keys in contents/config/main.xml).
*/

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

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
    property string cfg_backendPath
    property string cfg_backendPathDefault

    Kirigami.FormLayout {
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

        Item {
            Kirigami.FormData.isSection: true
        }

        QQC2.TextField {
            Kirigami.FormData.label: i18n("Backend path:")
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            placeholderText: "~/.local/bin/claude-usage-backend"
            text: page.cfg_backendPath
            onTextEdited: page.cfg_backendPath = text
        }
        QQC2.Label {
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 22
            text: i18n("Leave empty to use $HOME/.local/bin/claude-usage-backend (installed by scripts/install.sh).")
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            opacity: 0.7
        }
    }
}
