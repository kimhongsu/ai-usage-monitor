/*
 * 패널 위젯: 원본 classic-usage-widget 재현 (켜진 provider마다 블록 하나).
 *
 * 원본 좌표(높이 46px 기준)를 패널 높이에 비례해 그대로 배치합니다.
 *   divider  x=0 w=2 (+ x=2 w=1), y=10, h=25
 *   라벨     x=13 w=18          (1행 y=5, 2행 y=28, provider 하나에 7d만이면 y=16)
 *   provider-row x=41, 블록 사이 간격 3, 블록마다 막대 칸 수 ceil(10 / provider 수)
 *     블록 = 막대(칸 수 × 11 - 1, h=13, 칸 간격 1, radius 2) + 4 + 텍스트 w=62
 *     (블록 내부는 ProviderBlock.qml)
 * 그 오른쪽에 원본 tray 아이콘을 재현한 숫자 배지를 provider마다 하나씩 둡니다 (설정 showBadge).
 *
 * 읽는 값: root.enabledIds, root.provider(id), root.loading, root.nowSec,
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
    // 켜진 provider 순서대로 [{ id, usage }]. usage는 schema 2 provider 객체 또는 null(첫 응답 전).
    property var entries: root.enabledIds.map(function (id) {
        return { id: id, usage: root.provider(id) }
    })
    property bool loading: root.loading
    property real nowSec: root.nowSec
    property string usageDirection: Plasmoid.configuration.usageDirection === "remaining" ? "remaining" : "used"
    property bool showBadge: Plasmoid.configuration.showBadge
    property bool showDivider: Plasmoid.configuration.showDivider
    property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical

    readonly property int count: Math.max(1, entries ? entries.length : 0)
    readonly property bool single: count === 1
    readonly property int segments: Format.segmentsForCount(count)

    // provider가 하나일 때 라벨 열 배치는 그 provider 상태를 따릅니다.
    readonly property var firstLayout: Format.panelLayout(entries && entries.length ? entries[0].usage : null,
                                                          entries && entries.length ? entries[0].id : "")
    readonly property bool lastHasColumn: !!entries && entries.length > 0
        && Format.panelLayout(entries[entries.length - 1].usage, entries[entries.length - 1].id).modelColumn

    // ---- 색상 ----
    readonly property color themeBackground: Kirigami.Theme.backgroundColor
    readonly property bool dark: Format.isDarkColor(themeBackground.r, themeBackground.g, themeBackground.b)
    readonly property var colors: Format.palette(dark)

    readonly property string sessionLabel: i18nc("5-hour usage window, keep very short", "5h")
    readonly property string weeklyLabel: i18nc("7-day usage window, keep very short", "7d")
    // provider가 하나면 그 provider의 weekly 라벨(예: 30d)을 라벨 열에 씁니다.
    readonly property string firstWeeklyLabel: Format.weeklyLabel(entries && entries.length ? entries[0].usage : null,
                                                                  weeklyLabel)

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

    readonly property real leftPad: (showDivider ? 13 : 3) * s
    readonly property real labelWidth: Math.ceil(Math.max(18 * s, labelMetrics.advanceWidth))
    readonly property real barOffset: labelWidth + 10 * s                      // 원본 41 - 13 - 18
    readonly property real barWidth: (segments * 11 - 1) * s
    readonly property real valueGap: 4 * s
    readonly property real valueWidth: Math.ceil(Math.max(62 * s, valueMetrics.advanceWidth + 2))
    readonly property real rowHeight: 13 * s
    readonly property real blockGap: 3 * s

    readonly property real contentWidth: leftPad + barOffset + providerRow.implicitWidth + (lastHasColumn ? 0 : 1 * s)
    readonly property real badgeSide: Math.max(12, Math.round(16 * s))
    readonly property real badgeGap: 6 * s
    readonly property real badgeSpacing: Math.round(4 * s)
    readonly property real badgesWidth: count * badgeSide + (count - 1) * badgeSpacing
    readonly property real horizontalWidth: Math.ceil(contentWidth + (showBadge ? badgeGap + badgesWidth + 2 * s : 0))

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

        // 5h / 7d 라벨 열 (한 번만). provider가 하나일 때는 원본처럼 그 provider 상태에 맞춥니다:
        //   7d만 있으면 7d 한 줄(y=16), 7d와 패널 모델이 있으면 두 줄 모두 7d.
        Text {
            visible: !compact.single || !compact.firstLayout.weeklyOnly || compact.firstLayout.modelRow
            x: compact.leftPad
            y: 5 * compact.s
            width: compact.labelWidth
            height: compact.rowHeight
            text: compact.single && compact.firstLayout.weeklyOnly ? compact.firstWeeklyLabel : compact.sessionLabel
            color: compact.colors.label
            font: labelMetrics.font
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }
        Text {
            x: compact.leftPad
            y: (compact.single && compact.firstLayout.weeklyOnly && !compact.firstLayout.modelRow ? 16 : 28) * compact.s
            width: compact.labelWidth
            height: compact.rowHeight
            text: compact.single ? compact.firstWeeklyLabel : compact.weeklyLabel
            color: compact.colors.label
            font: labelMetrics.font
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }

        // provider-row
        Row {
            id: providerRow
            x: compact.leftPad + compact.barOffset
            y: 0
            spacing: compact.blockGap

            Repeater {
                model: compact.entries

                delegate: ProviderBlock {
                    required property var modelData

                    width: implicitWidth
                    height: 46 * compact.s
                    providerId: modelData.id
                    usage: modelData.usage
                    loading: compact.loading
                    nowSec: compact.nowSec
                    usageDirection: compact.usageDirection
                    dark: compact.dark
                    single: compact.single
                    s: compact.s
                    font: labelMetrics.font
                    segments: compact.segments
                    barWidth: compact.barWidth
                    valueGap: compact.valueGap
                    valueWidth: compact.valueWidth
                    rowHeight: compact.rowHeight
                    labelWidth: compact.labelWidth
                    labelOffset: compact.barOffset
                    sessionLabel: compact.sessionLabel
                    weeklyLabel: compact.weeklyLabel
                }
            }
        }

        Row {
            visible: compact.showBadge
            x: compact.contentWidth + compact.badgeGap
            anchors.verticalCenter: parent.verticalCenter
            height: compact.badgeSide
            spacing: compact.badgeSpacing

            Repeater {
                model: compact.entries

                delegate: UsageBadge {
                    required property var modelData

                    width: compact.badgeSide
                    height: compact.badgeSide
                    providerId: modelData.id
                    usage: modelData.usage
                    loading: compact.loading
                    usageDirection: compact.usageDirection
                }
            }
        }
    }

    // =========================== 수직 패널 ===========================
    // 폭이 좁으므로 provider마다 배지 + 줄마다 `5h 40%` 텍스트와 얇은 10칸 막대를 세로로 쌓습니다.
    component VerticalBlock: Column {
        id: vBlock

        property string providerId: ""
        property var usage: null

        readonly property var pcolors: Format.providerColors(providerId, compact.dark)
        readonly property var layoutState: Format.panelLayout(usage, providerId)
        readonly property var model: Format.findModel(usage, layoutState.modelId)
        readonly property string modelLabel: model && model.label ? model.label : layoutState.modelId
        readonly property bool creditsAvailable: Format.creditsAvailable(usage)

        spacing: compact.vMargin

        UsageBadge {
            visible: compact.showBadge
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.round(Math.min(parent.width, 32))
            height: width
            providerId: vBlock.providerId
            usage: vBlock.usage
            loading: compact.loading
            usageDirection: compact.usageDirection
        }

        Repeater {
            model: [
                {
                    show: !vBlock.layoutState.weeklyOnly,
                    label: compact.sessionLabel,
                    line: Format.usageLine(vBlock.usage, "session", compact.usageDirection, compact.nowSec, compact.loading),
                    value: Format.windowDisplay(vBlock.usage, "session", compact.usageDirection),
                    bar: Format.windowAvailable(vBlock.usage, "session"),
                    credits: false
                },
                {
                    show: true,
                    label: Format.weeklyLabel(vBlock.usage, compact.weeklyLabel),
                    line: vBlock.creditsAvailable ? Format.creditsText(vBlock.usage)
                        : Format.usageLine(vBlock.usage, "weekly", compact.usageDirection, compact.nowSec, compact.loading),
                    value: Format.windowDisplay(vBlock.usage, "weekly", compact.usageDirection),
                    bar: true,
                    credits: vBlock.creditsAvailable
                },
                {
                    show: vBlock.layoutState.modelAvailable,
                    label: vBlock.modelLabel,
                    line: Format.modelUsageLine(vBlock.usage, vBlock.layoutState.modelId, compact.usageDirection, compact.nowSec, compact.loading),
                    value: Format.modelDisplay(vBlock.usage, vBlock.layoutState.modelId, compact.usageDirection),
                    bar: true,
                    credits: false,
                    model: true
                }
            ]

            delegate: Column {
                id: vRow
                required property var modelData

                visible: modelData.show
                width: vBlock.width
                spacing: Math.max(1, Math.round(compact.vMargin / 2))

                Text {
                    width: parent.width
                    // 좁은 폭에서는 countdown을 빼고 값만 보여 줍니다.
                    text: vRow.modelData.label + " " + vRow.modelData.line.split(" · ")[0]
                    color: vRow.modelData.credits ? compact.colors.credits
                         : vRow.modelData.model ? vBlock.pcolors.modelValue : vBlock.pcolors.value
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
                        fillColor: vRow.modelData.model ? vBlock.pcolors.modelFill : vBlock.pcolors.fill
                        trackColor: compact.colors.track
                    }
                    SegmentBar {
                        anchors.fill: parent
                        visible: vRow.modelData.credits
                        segments: 10
                        gap: 1
                        radius: 1
                        value: Format.creditsDisplay(vBlock.usage, compact.usageDirection)
                        fillColor: compact.colors.credits
                        showTrack: false
                    }
                }
            }
        }
    }

    Column {
        id: verticalColumn
        visible: compact.vertical
        anchors.horizontalCenter: parent.horizontalCenter
        y: compact.vMargin
        width: compact.vWidth - 2 * compact.vMargin
        // provider 사이는 한 줄 간격의 두 배로 띄웁니다.
        spacing: 2 * compact.vMargin

        Repeater {
            model: compact.entries

            delegate: VerticalBlock {
                required property var modelData

                width: verticalColumn.width
                providerId: modelData.id
                usage: modelData.usage
            }
        }
    }
}
