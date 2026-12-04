/*
 * 패널 위젯: 원본 classic-usage-widget(Claude Code만) 재현.
 *
 * 원본 좌표(높이 46px 기준)를 패널 높이에 비례해 그대로 배치합니다.
 *   divider  x=0 w=2 (+ x=2 w=1), y=10, h=25
 *   라벨     x=13 w=18          (1행 y=5, 2행 y=28, 한 줄만이면 y=16)
 *   막대     x=41 w=109 h=13 (10칸, 간격 1, radius 2)
 *   텍스트   막대 +4px, w=62
 *   Fable    오른쪽에 +3px 열: 1행 8칸 막대 w=87, 2행 `Fable 12% · 4d` w=90
 * 그 오른쪽에 원본 tray 아이콘을 재현한 숫자 배지를 둡니다 (설정 showBadge).
 *
 * 읽는 값: root.usage, root.loading, root.nowSec,
 *          Plasmoid.configuration.usageDirection / showBadge / showDivider
 */
import QtQuick
import QtQuick.Layouts

import org.kde.kirigami as Kirigami
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

import "../code/format.js" as Format

Item {
    id: compact

    // ---- 입력 ----
    property var usage: root.usage
    property bool loading: root.loading
    property real nowSec: root.nowSec
    property string usageDirection: Plasmoid.configuration.usageDirection === "remaining" ? "remaining" : "used"
    property bool showBadge: Plasmoid.configuration.showBadge
    property bool showDivider: Plasmoid.configuration.showDivider
    property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical

    // ---- 데이터 상태 (원본 theme data context) ----
    readonly property bool sessionAvailable: Format.windowAvailable(usage, "session")
    readonly property bool weeklyAvailable: Format.windowAvailable(usage, "weekly")
    readonly property bool creditsAvailable: Format.creditsAvailable(usage)
    readonly property bool fableAvailable: Format.modelAvailable(usage, "fable")
    readonly property var fableModel: Format.findModel(usage, "fable")
    readonly property string fableLabel: fableModel && fableModel.label ? fableModel.label : "Fable"
    // 원본 `claude.weekly.available && !claude.session.available`
    readonly property bool weeklyOnly: weeklyAvailable && !sessionAvailable

    readonly property string sessionLine: Format.usageLine(usage, "session", usageDirection, nowSec, loading)
    readonly property string weeklyLine: Format.usageLine(usage, "weekly", usageDirection, nowSec, loading)
    readonly property string fableLine: Format.modelUsageLine(usage, "fable", usageDirection, nowSec, loading)
    readonly property string creditsLine: Format.creditsText(usage)

    readonly property real sessionValue: Format.windowDisplay(usage, "session", usageDirection)
    readonly property real weeklyValue: Format.windowDisplay(usage, "weekly", usageDirection)
    readonly property real creditsValue: Format.creditsDisplay(usage, usageDirection)
    readonly property real fableValue: Format.modelDisplay(usage, "fable", usageDirection)

    // ---- 색상 ----
    readonly property color themeBackground: Kirigami.Theme.backgroundColor
    readonly property bool dark: Format.isDarkColor(themeBackground.r, themeBackground.g, themeBackground.b)
    readonly property var colors: Format.palette(dark)

    readonly property string sessionLabel: i18nc("5-hour usage window, keep very short", "5h")
    readonly property string weeklyLabel: i18nc("7-day usage window, keep very short", "7d")

    // ---- 기하 (수평 패널) ----
    readonly property real s: Math.max(0.1, (vertical ? 46 : height) / 46)
    readonly property real fontPx: 12 * s

    TextMetrics {
        id: labelMetrics
        font.family: Kirigami.Theme.defaultFont.family
        font.pixelSize: Math.max(1, compact.fontPx)
        font.weight: Font.Medium
        text: compact.sessionLabel.length > compact.weeklyLabel.length ? compact.sessionLabel : compact.weeklyLabel
    }

    TextMetrics {
        id: valueMetrics
        font: labelMetrics.font
        // 가장 긴 일반적인 값. 원본 Segoe UI보다 넓은 글꼴에서도 잘리지 않게 열 폭을 넓힙니다.
        text: "100% · 4.5d"
    }

    TextMetrics {
        id: fableMetrics
        font: labelMetrics.font
        text: compact.fableLabel + " 100% · 4.5d"
    }

    readonly property real leftPad: (showDivider ? 13 : 3) * s
    readonly property real labelWidth: Math.ceil(Math.max(18 * s, labelMetrics.advanceWidth))
    readonly property real barOffset: labelWidth + 10 * s                      // 원본 41 - 13 - 18
    readonly property real barWidth: 109 * s
    readonly property real valueGap: 4 * s
    readonly property real valueWidth: Math.ceil(Math.max(62 * s, valueMetrics.advanceWidth + 2))
    readonly property real fableWidth: Math.ceil(Math.max(90 * s, fableMetrics.advanceWidth + 2))
    readonly property real rowHeight: 13 * s

    // Fable 열 (weekly만 있는 경우는 2행으로 들어가므로 별도 열 없음)
    readonly property bool fableColumn: fableAvailable && !weeklyOnly
    readonly property real rowsWidth: leftPad + barOffset + barWidth + valueGap
        + (weeklyOnly && fableAvailable ? Math.max(valueWidth, fableWidth) : valueWidth)
    readonly property real fableX: rowsWidth + 3 * s
    readonly property real contentWidth: fableColumn ? fableX + fableWidth : rowsWidth + 1 * s
    readonly property real badgeSide: Math.max(12, Math.round(16 * s))
    readonly property real badgeGap: 6 * s
    readonly property real horizontalWidth: Math.ceil(contentWidth + (showBadge ? badgeGap + badgeSide + 2 * s : 0))

    // ---- 기하 (수직 패널) ----
    readonly property real vWidth: width
    readonly property real vFontPx: Math.max(7, Math.round(vWidth * 0.24))
    readonly property real vBarHeight: Math.max(3, Math.round(vWidth * 0.12))
    readonly property real vMargin: Math.max(2, Math.round(vWidth * 0.08))

    Layout.minimumWidth: vertical ? 0 : horizontalWidth
    Layout.preferredWidth: vertical ? -1 : horizontalWidth
    Layout.maximumWidth: vertical ? Infinity : horizontalWidth
    readonly property real verticalHeight: Math.ceil(verticalColumn.implicitHeight + 2 * vMargin)

    Layout.minimumHeight: vertical ? verticalHeight : 0
    Layout.preferredHeight: vertical ? verticalHeight : -1
    Layout.maximumHeight: vertical ? verticalHeight : Infinity

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        onClicked: root.expanded = !root.expanded
    }

    // =========================== 수평 패널 ===========================
    Item {
        id: horizontalLayout
        visible: !compact.vertical
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        width: compact.horizontalWidth
        height: 46 * compact.s

        // grip / divider
        Rectangle {
            visible: compact.showDivider
            x: 0
            y: 10 * compact.s
            width: 2 * compact.s
            height: 25 * compact.s
            color: compact.colors.dividerLeft
        }
        Rectangle {
            visible: compact.showDivider
            x: 2 * compact.s
            y: 10 * compact.s
            width: 1 * compact.s
            height: 25 * compact.s
            color: compact.colors.dividerRight
        }

        // 1행: 5h (weekly만 있으면 7d)
        UsageRow {
            id: firstRow
            visible: !compact.weeklyOnly || compact.fableAvailable
            x: compact.leftPad
            y: 5 * compact.s
            width: compact.barOffset + compact.barWidth + compact.valueGap + compact.valueWidth
            height: compact.rowHeight
            scaleFactor: compact.s
            labelWidth: compact.labelWidth
            barOffset: compact.barOffset
            barWidth: compact.barWidth
            valueGap: compact.valueGap
            valueWidth: compact.valueWidth
            fontPixelSize: compact.fontPx

            label: compact.weeklyOnly ? compact.weeklyLabel : compact.sessionLabel
            barValue: compact.weeklyOnly ? compact.weeklyValue : compact.sessionValue
            // 원본: 5h 막대와 값은 session.available일 때만, weekly 막대는 항상
            barVisible: compact.weeklyOnly || compact.sessionAvailable
            valueVisible: compact.weeklyOnly || compact.sessionAvailable
            valueText: compact.weeklyOnly && compact.creditsAvailable ? compact.creditsLine
                     : compact.weeklyOnly ? compact.weeklyLine : compact.sessionLine
            overlayVisible: compact.weeklyOnly && compact.creditsAvailable
            overlayValue: compact.creditsValue
            overlayColor: compact.colors.credits

            labelColor: compact.colors.label
            fillColor: compact.colors.fill
            trackColor: compact.colors.track
            valueColor: overlayVisible ? compact.colors.credits : compact.colors.value
        }

        // 2행: 7d (credits가 있으면 credits 막대 overlay + `$x.xx`)
        //      weekly만 있고 Fable이 있으면 2행은 Fable 주간 한도
        UsageRow {
            id: secondRow
            readonly property bool fableRow: compact.weeklyOnly && compact.fableAvailable
            readonly property bool singleRow: compact.weeklyOnly && !compact.fableAvailable

            x: compact.leftPad
            y: (singleRow ? 16 : 28) * compact.s
            width: compact.barOffset + compact.barWidth + compact.valueGap + valueWidth
            height: compact.rowHeight
            scaleFactor: compact.s
            labelWidth: compact.labelWidth
            barOffset: compact.barOffset
            barWidth: compact.barWidth
            valueGap: compact.valueGap
            valueWidth: fableRow ? compact.fableWidth : compact.valueWidth
            fontPixelSize: compact.fontPx

            label: compact.weeklyLabel
            barValue: fableRow ? compact.fableValue : compact.weeklyValue
            barVisible: true
            valueVisible: true
            valueText: fableRow ? compact.fableLabel + " " + compact.fableLine
                     : compact.creditsAvailable ? compact.creditsLine : compact.weeklyLine
            overlayVisible: !fableRow && compact.creditsAvailable
            overlayValue: compact.creditsValue
            overlayColor: compact.colors.credits

            labelColor: compact.colors.label
            fillColor: fableRow ? compact.colors.modelFill : compact.colors.fill
            trackColor: compact.colors.track
            valueColor: fableRow ? compact.colors.modelValue
                      : overlayVisible ? compact.colors.credits : compact.colors.value
        }

        // Fable 열 (원본 fable-provider): 1행 8칸 막대, 2행 텍스트
        SegmentBar {
            visible: compact.fableColumn
            x: compact.fableX
            y: 5 * compact.s
            width: 87 * compact.s
            height: compact.rowHeight
            segments: 8
            gap: compact.s
            radius: 2 * compact.s
            value: compact.fableValue
            fillColor: compact.colors.modelFill
            trackColor: compact.colors.track
        }
        Text {
            visible: compact.fableColumn
            x: compact.fableX
            y: 28 * compact.s
            width: compact.fableWidth
            height: compact.rowHeight
            text: compact.fableLabel + " " + compact.fableLine
            color: compact.colors.modelValue
            font: labelMetrics.font
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }

        UsageBadge {
            visible: compact.showBadge
            x: compact.contentWidth + compact.badgeGap
            anchors.verticalCenter: parent.verticalCenter
            width: compact.badgeSide
            height: compact.badgeSide
            usage: compact.usage
            loading: compact.loading
            usageDirection: compact.usageDirection
        }
    }

    // =========================== 수직 패널 ===========================
    // 폭이 좁으므로 배지 + 줄마다 `5h 40%` 텍스트와 얇은 10칸 막대를 세로로 쌓습니다.
    Column {
        id: verticalColumn
        visible: compact.vertical
        anchors.horizontalCenter: parent.horizontalCenter
        y: compact.vMargin
        width: compact.vWidth - 2 * compact.vMargin
        spacing: compact.vMargin

        UsageBadge {
            visible: compact.showBadge
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.round(Math.min(parent.width, 32))
            height: width
            usage: compact.usage
            loading: compact.loading
            usageDirection: compact.usageDirection
        }

        Repeater {
            model: [
                {
                    show: !compact.weeklyOnly,
                    label: compact.sessionLabel,
                    line: compact.sessionLine,
                    value: compact.sessionValue,
                    bar: compact.sessionAvailable,
                    credits: false
                },
                {
                    show: true,
                    label: compact.weeklyLabel,
                    line: compact.creditsAvailable ? compact.creditsLine : compact.weeklyLine,
                    value: compact.weeklyValue,
                    bar: true,
                    credits: compact.creditsAvailable
                },
                {
                    show: compact.fableAvailable,
                    label: compact.fableLabel,
                    line: compact.fableLine,
                    value: compact.fableValue,
                    bar: true,
                    credits: false,
                    model: true
                }
            ]

            delegate: Column {
                id: vRow
                required property var modelData

                visible: modelData.show
                width: verticalColumn.width
                spacing: Math.max(1, Math.round(compact.vMargin / 2))

                Text {
                    width: parent.width
                    // 좁은 폭에서는 countdown을 빼고 값만 보여 줍니다.
                    text: vRow.modelData.label + " " + vRow.modelData.line.split(" · ")[0]
                    color: vRow.modelData.credits ? compact.colors.credits
                         : vRow.modelData.model ? compact.colors.modelValue : compact.colors.value
                    font.family: Kirigami.Theme.defaultFont.family
                    font.pixelSize: compact.vFontPx
                    font.weight: Font.Medium
                    // 좁은 패널에서는 글꼴을 줄여 한 줄에 맞춥니다.
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: 6
                    horizontalAlignment: Text.AlignHCenter
                    textFormat: Text.PlainText
                }

                Item {
                    width: parent.width
                    height: compact.vBarHeight

                    SegmentBar {
                        anchors.fill: parent
                        visible: vRow.modelData.bar
                        segments: 10
                        gap: 1
                        radius: 1
                        value: vRow.modelData.value
                        fillColor: vRow.modelData.model ? compact.colors.modelFill : compact.colors.fill
                        trackColor: compact.colors.track
                    }
                    SegmentBar {
                        anchors.fill: parent
                        visible: vRow.modelData.credits
                        segments: 10
                        gap: 1
                        radius: 1
                        value: compact.creditsValue
                        fillColor: compact.colors.credits
                        showTrack: false
                    }
                }
            }
        }
    }
}
