/*
 * 패널 위젯: 원본 classic-usage-widget 재현 (켜진 provider마다 블록 하나).
 *
 * 원본 좌표(높이 46px 기준)를 패널 높이에 비례해 그대로 배치합니다.
 * 켜진 provider마다 아래 단위를 하나씩 가로로 놓습니다 (단위 사이 공백 8):
 *   divider  x=0 w=2 (+ x=2 w=1), y=10, h=25
 *   라벨     x=13 w=18          (1행 y=4, 2행 y=25, 7d만이면 y=14.5)
 *   블록     라벨 오른쪽 +3, 막대 칸 수 ceil(10 / provider 수)
 *     블록 = 막대(칸 수 × 11 - 1, h=17, 칸 간격 1, radius 2) + 3 + 값(13px, 막대 채움 색)
 *     (블록 내부는 ProviderBlock.qml)
 * 그 오른쪽에 원본 tray 아이콘을 재현한 숫자 배지를 provider마다 하나씩 둡니다 (설정 showBadge).
 *
 * 읽는 값: root.enabledIds, root.provider(id), root.loading, root.nowSec,
 *          Plasmoid.configuration.usageDirection / showBadge / showDivider / showPanelModel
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
    property bool showPanelModel: Plasmoid.configuration.showPanelModel
    property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical

    readonly property int count: Math.max(1, entries ? entries.length : 0)
    readonly property int segments: Format.segmentsForCount(count)

    readonly property bool lastHasColumn: !!entries && entries.length > 0
        && Format.panelLayout(entries[entries.length - 1].usage, entries[entries.length - 1].id, showPanelModel).modelColumn

    // ---- 색상 ----
    readonly property color themeBackground: Kirigami.Theme.backgroundColor
    readonly property bool dark: Format.isDarkColor(themeBackground.r, themeBackground.g, themeBackground.b)
    readonly property var colors: Format.palette(dark)

    readonly property string sessionLabel: i18nc("5-hour usage window, keep very short", "5h")
    readonly property string weeklyLabel: i18nc("7-day usage window, keep very short", "7d")

    // ---- 기하 (수평 패널) ----
    readonly property real s: Math.max(0.1, (vertical ? 46 : height) / 46)
    readonly property real fontPx: 13 * s                                       // 5h/7d 라벨
    readonly property real valueFontPx: 13 * s

    TextMetrics {
        id: labelMetrics
        font.family: Kirigami.Theme.defaultFont.family
        font.pixelSize: Math.max(1, compact.fontPx)
        font.weight: Font.Medium
        text: compact.sessionLabel.length > compact.weeklyLabel.length ? compact.sessionLabel : compact.weeklyLabel
    }

    readonly property real leftPad: (showDivider ? 13 : 3) * s
    readonly property real labelWidth: Math.ceil(labelMetrics.advanceWidth)
    // 라벨↔막대와 막대↔값 사이는 같은 최소 간격
    readonly property real valueGap: 3 * s
    readonly property real barOffset: labelWidth + valueGap
    readonly property real barWidth: (segments * 11 - 1) * s
    readonly property real rowHeight: 17 * s
    readonly property real row1Y: 4 * s
    readonly property real row2Y: 25 * s
    readonly property real singleRowY: 14.5 * s                                // 46 높이의 가운데
    readonly property real blockGap: 3 * s

    // 단위 사이 공백 (앞 단위의 값 텍스트와 다음 단위의 divider 사이)
    readonly property real unitGap: 8 * s
    readonly property real contentWidth: providerRow.implicitWidth + (lastHasColumn ? 0 : 1 * s)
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

        // provider마다 단위 하나: divider + 5h/7d 라벨 열 + 막대 블록.
        // 체크한 provider 수만큼 단위가 생기고 없어집니다.
        Row {
            id: providerRow
            x: 0
            y: 0
            spacing: compact.unitGap

            Repeater {
                model: compact.entries

                delegate: ProviderUnit {
                    required property var modelData

                    providerId: modelData.id
                    usage: modelData.usage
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

    // =========================== provider 단위 (수평) ===========================
    // 원본 provider 하나일 때의 배치를 그대로 씁니다:
    //   divider x=0 (+2), 라벨 x=leftPad (1행 y=5, 2행 y=28, 7d만 있으면 y=16), 막대 x=leftPad+barOffset
    component ProviderUnit: Item {
        id: unit

        property string providerId: ""
        property var usage: null

        readonly property var layoutState: Format.panelLayout(usage, providerId, compact.showPanelModel)
        readonly property string ownWeeklyLabel: Format.weeklyLabel(usage, compact.weeklyLabel)

        // weekly 창이 7d가 아니면(예: `30d`) 라벨이 더 넓으므로 이 단위의 라벨 열만 넓힙니다.
        TextMetrics {
            id: ownLabelMetrics
            font: labelMetrics.font
            text: unit.ownWeeklyLabel
        }
        readonly property real labelWidth: Math.max(compact.labelWidth, Math.ceil(ownLabelMetrics.advanceWidth))
        readonly property real barOffset: labelWidth + compact.valueGap

        implicitWidth: compact.leftPad + unit.barOffset + block.implicitWidth
        width: implicitWidth
        height: 46 * compact.s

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

        // 7d만 있으면 7d 한 줄(가운데), 7d와 패널 모델이 있으면 두 줄 모두 7d.
        Text {
            visible: !unit.layoutState.weeklyOnly || unit.layoutState.modelRow
            x: compact.leftPad
            y: compact.row1Y
            width: unit.labelWidth
            height: compact.rowHeight
            text: unit.layoutState.weeklyOnly ? unit.ownWeeklyLabel : compact.sessionLabel
            color: compact.colors.label
            font: labelMetrics.font
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }
        Text {
            x: compact.leftPad
            y: unit.layoutState.weeklyOnly && !unit.layoutState.modelRow ? compact.singleRowY : compact.row2Y
            width: unit.labelWidth
            height: compact.rowHeight
            text: unit.ownWeeklyLabel
            color: compact.colors.label
            font: labelMetrics.font
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }

        ProviderBlock {
            id: block
            x: compact.leftPad + unit.barOffset
            y: 0
            width: implicitWidth
            height: 46 * compact.s
            providerId: unit.providerId
            usage: unit.usage
            loading: compact.loading
            nowSec: compact.nowSec
            usageDirection: compact.usageDirection
            dark: compact.dark
            showModel: compact.showPanelModel
            // 라벨은 단위가 그리므로 블록은 provider 하나일 때처럼 배치합니다.
            single: true
            s: compact.s
            font: labelMetrics.font
            valuePixelSize: compact.valueFontPx
            valueGap: compact.valueGap
            segments: compact.segments
            barWidth: compact.barWidth
            rowHeight: compact.rowHeight
            row1Y: compact.row1Y
            row2Y: compact.row2Y
            singleRowY: compact.singleRowY
            labelWidth: unit.labelWidth
            labelOffset: unit.barOffset
            sessionLabel: compact.sessionLabel
            weeklyLabel: compact.weeklyLabel
        }
    }

    // =========================== 수직 패널 ===========================
    // 폭이 좁으므로 provider마다 배지 + 줄마다 `5h 40%` 텍스트와 얇은 10칸 막대를 세로로 쌓습니다.
    component VerticalBlock: Column {
        id: vBlock

        property string providerId: ""
        property var usage: null

        readonly property var pcolors: Format.providerColors(providerId, compact.dark)
        readonly property var layoutState: Format.panelLayout(usage, providerId, compact.showPanelModel)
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
