/*
 * 패널 위젯에서 provider 하나의 블록 (원본 classic-usage-widget의 <provider>-provider 슬롯).
 *
 * 왼쪽 끝 x=0이 막대 왼쪽 끝입니다.
 *   1행: 5h 막대 (7d만 있으면 7d)
 *   2행: 7d 막대 (credits가 있으면 credits overlay + `$x.xx`,
 *        7d만 있고 패널 모델이 있으면 모델 주간 한도)
 *   값(`12%`)은 막대 오른쪽 valueGap 뒤에 막대 채움 색으로 오른쪽 정렬해 쓰고,
 *   그 뒤 timeGap에 남은 시간(`3h`, `6d`, `25m`)을 라벨 글꼴로 씁니다 (모델·credits 줄은 없음).
 *   5h·7d·모델 막대에는 균등 사용 기준선(세로 점선)을 긋습니다 (credits 줄은 없음).
 *   패널 모델 열(설정 showPanelModel): 값 끝 + valueGap, 1행 모델 이름(12px + 1px), 2행 모델 막대 + 값
 *   값 열 폭은 지금 보이는 값 중 가장 긴 것에 맞춥니다.
 *   막대 폭은 칸 수 × 11 - 1 (칸 수 = ceil(10 / provider 수)).
 *
 * 5h/7d 라벨 열은 CompactRepresentation이 한 번만 그립니다. 예외로 provider가
 * 여럿이고 이 블록의 두 줄이 모두 7d이거나 weekly 창이 7d가 아닐 때(예: 30d)는 블록 안에 자체 라벨을 둡니다
 * (원본 테마의 <provider>-window-label / <model>-window-label 동작).
 *
 * provider 전용 값(색, 패널 모델)은 format.js PROVIDERS 표에서 providerId로 찾습니다.
 */
import QtQuick

import "../code/format.js" as Format

Item {
    id: block

    // ---- 입력 ----
    property string providerId: ""
    property var usage: null
    property bool loading: false
    property real nowSec: 0
    property string usageDirection: "used"
    property bool dark: true
    property bool single: true          // 켜진 provider가 하나뿐인가
    property bool showModel: true       // 설정 showPanelModel

    // 기하와 글꼴 (CompactRepresentation이 공통으로 계산)
    property real s: 1
    property font font
    property real valuePixelSize: 13 * s
    property real valueGap: 3 * s
    property int segments: 10
    property real barWidth: 109 * s
    property real rowHeight: 17 * s
    property real row1Y: 4 * s
    property real row2Y: 25 * s
    property real singleRowY: 14.5 * s
    property real labelWidth: 18 * s
    property real labelOffset: 21 * s   // 라벨 왼쪽 끝 → 막대 왼쪽 끝
    property string sessionLabel: "5h"
    property string weeklyLabel: "7d"

    // ---- 데이터 상태 ----
    readonly property var colors: Format.palette(dark)
    readonly property var pcolors: Format.providerColors(providerId, dark)
    readonly property var layoutState: Format.panelLayout(usage, providerId, showModel)
    readonly property bool weeklyOnly: layoutState.weeklyOnly
    readonly property bool sessionAvailable: Format.windowAvailable(usage, "session")
    readonly property bool creditsAvailable: Format.creditsAvailable(usage)
    readonly property string modelId: layoutState.modelId
    readonly property bool modelRow: layoutState.modelRow
    readonly property bool modelColumn: layoutState.modelColumn
    readonly property var model: Format.findModel(usage, modelId)
    readonly property string modelLabel: model && model.label ? model.label : modelId

    readonly property string sessionText: Format.lineValue(Format.usageLine(usage, "session", usageDirection, nowSec, loading))
    readonly property string weeklyText: Format.lineValue(Format.usageLine(usage, "weekly", usageDirection, nowSec, loading))
    readonly property string modelText: Format.lineValue(Format.modelUsageLine(usage, modelId, usageDirection, nowSec, loading))
    readonly property string creditsText: Format.creditsText(usage)
    readonly property string sessionReset: Format.windowResetShort(usage, "session", usageDirection, nowSec, loading)
    readonly property string weeklyReset: Format.windowResetShort(usage, "weekly", usageDirection, nowSec, loading)
    readonly property real sessionPace: Format.windowPace(usage, "session", usageDirection, nowSec, loading)
    readonly property real weeklyPace: Format.windowPace(usage, "weekly", usageDirection, nowSec, loading)
    readonly property real modelPace: Format.modelPace(usage, modelId, usageDirection, nowSec, loading)

    readonly property real sessionValue: Format.windowDisplay(usage, "session", usageDirection)
    readonly property real weeklyValue: Format.windowDisplay(usage, "weekly", usageDirection)
    readonly property real creditsValue: Format.creditsDisplay(usage, usageDirection)
    readonly property real modelValue: Format.modelDisplay(usage, modelId, usageDirection)

    // ---- 기하 ----
    // provider가 하나이고 7d만 있으면 한 줄을 가운데에 둡니다.
    readonly property bool singleRow: single && weeklyOnly && !modelRow
    // weekly 막대가 7d가 아닌 창(예: Codex 무료 요금제 30d)이면 공통 라벨 열과 맞지 않으므로
    // provider가 여럿일 때 블록 안에 자체 라벨을 둡니다.
    readonly property string ownWeeklyLabel: Format.weeklyLabel(usage, weeklyLabel)
    readonly property bool innerLabels: !single && (modelRow || ownWeeklyLabel !== weeklyLabel)
    readonly property real barX: innerLabels ? labelOffset : 0

    // 모델 이름 글꼴: 12px 글꼴(정수 px로 바뀐 값) + 1px. pixelSize가 정수라 13 * s와는 결과가 다를 수 있습니다.
    property font modelLabelFont: Qt.font({
        family: block.font.family,
        pixelSize: Math.max(1, Qt.font({ pixelSize: Math.max(1, 12 * block.s) }).pixelSize + block.s),
        weight: block.font.weight
    })

    TextMetrics {
        id: modelMetrics
        font: block.modelLabelFont
        text: block.modelLabel
    }

    // 1행, 2행 값
    readonly property string row1Text: weeklyOnly && creditsAvailable ? creditsText
        : weeklyOnly ? weeklyText : sessionText
    readonly property bool row1ValueVisible: (!weeklyOnly || modelRow) && (weeklyOnly || sessionAvailable)
    readonly property string row2Text: modelRow ? modelLabel + " " + modelText
        : creditsAvailable ? creditsText : weeklyText
    // 남은 시간: 모델 줄(7d와 같음)과 credits 줄에는 쓰지 않습니다.
    readonly property string row1Time: !row1ValueVisible ? ""
        : weeklyOnly ? (creditsAvailable ? "" : weeklyReset) : sessionReset
    readonly property string row2Time: modelRow || creditsAvailable ? "" : weeklyReset

    property real timeGap: 2 * s
    TextMetrics {
        id: row1TimeMetrics
        font: block.font
        text: block.row1Time
    }
    TextMetrics {
        id: row2TimeMetrics
        font: block.font
        text: block.row2Time
    }
    readonly property real timeWidth: Math.ceil(Math.max(row1TimeMetrics.advanceWidth, row2TimeMetrics.advanceWidth))

    // 값 열 폭: 지금 보이는 값 중 가장 긴 것. 모델 열은 그 끝에서 valueGap 뒤에 둡니다 (라벨↔막대, 막대↔값과 같은 간격).
    TextMetrics {
        id: row1Metrics
        font: valueMetrics.font
        text: block.row1ValueVisible ? block.row1Text : ""
    }
    TextMetrics {
        id: row2Metrics
        font: valueMetrics.font
        text: block.row2Text
    }
    // 모델 값 열 폭("100%" 기준)
    TextMetrics {
        id: valueMetrics
        font.family: block.font.family
        font.pixelSize: Math.max(1, block.valuePixelSize)
        font.weight: Font.Bold
        text: "100%"
    }

    readonly property real valueWidth: Math.ceil(Math.max(row1Metrics.advanceWidth, row2Metrics.advanceWidth))
    readonly property real rowsWidth: barX + barWidth + valueGap + valueWidth
        + (timeWidth > 0 ? timeGap + timeWidth : 0)

    // 모델 막대: 최대 6칸. 열 폭은 막대 + 값, 모델 이름보다는 넓게.
    readonly property int modelSegments: Math.min(6, segments)
    readonly property real modelBarWidth: (modelSegments * 11 - 1) * s
    readonly property real modelValueWidth: Math.ceil(valueMetrics.advanceWidth + 1)
    readonly property real modelWidth: Math.ceil(Math.max(modelBarWidth + valueGap + modelValueWidth, modelMetrics.advanceWidth + 2))
    readonly property real modelX: rowsWidth + valueGap

    implicitWidth: modelColumn ? modelX + modelWidth : rowsWidth
    implicitHeight: 46 * s

    // 1행: 5h (7d만 있으면 7d)
    UsageRow {
        visible: !block.weeklyOnly || block.modelRow
        x: 0
        y: block.row1Y
        width: block.rowsWidth
        height: block.rowHeight
        scaleFactor: block.s
        labelWidth: block.labelWidth
        labelVisible: block.innerLabels
        barOffset: block.barX
        barWidth: block.barWidth
        valueGap: block.valueGap
        valueWidth: block.valueWidth
        segments: block.segments
        fontPixelSize: block.font.pixelSize
        valuePixelSize: block.valuePixelSize

        label: block.weeklyOnly ? block.ownWeeklyLabel : block.sessionLabel
        barValue: block.weeklyOnly ? block.weeklyValue : block.sessionValue
        // 원본: 5h 막대와 값은 session.available일 때만, weekly 막대는 항상
        barVisible: block.weeklyOnly || block.sessionAvailable
        valueVisible: block.weeklyOnly || block.sessionAvailable
        valueText: block.row1Text
        paceValue: block.weeklyOnly ? (block.creditsAvailable ? -1 : block.weeklyPace) : block.sessionPace
        paceColor: block.colors.pace
        valueAlignment: Text.AlignRight
        timeText: block.row1Time
        timeGap: block.timeGap
        timeWidth: block.timeWidth
        overlayVisible: block.weeklyOnly && block.creditsAvailable
        overlayValue: block.creditsValue
        overlayColor: block.colors.credits

        labelColor: block.colors.label
        fillColor: block.pcolors.fill
        trackColor: block.colors.track
    }

    // 2행: 7d (credits가 있으면 credits 막대 overlay + `$x.xx`)
    //      7d만 있고 패널 모델이 있으면 2행은 모델 주간 한도
    UsageRow {
        x: 0
        y: block.singleRow ? block.singleRowY : block.row2Y
        width: block.rowsWidth
        height: block.rowHeight
        scaleFactor: block.s
        labelWidth: block.labelWidth
        labelVisible: block.innerLabels
        barOffset: block.barX
        barWidth: block.barWidth
        valueGap: block.valueGap
        valueWidth: block.valueWidth
        segments: block.segments
        fontPixelSize: block.font.pixelSize
        valuePixelSize: block.valuePixelSize

        label: block.ownWeeklyLabel
        barValue: block.modelRow ? block.modelValue : block.weeklyValue
        barVisible: true
        valueVisible: true
        valueText: block.row2Text
        paceValue: block.modelRow ? block.modelPace : block.creditsAvailable ? -1 : block.weeklyPace
        paceColor: block.colors.pace
        valueAlignment: Text.AlignRight
        timeText: block.row2Time
        timeGap: block.timeGap
        timeWidth: block.timeWidth
        overlayVisible: !block.modelRow && block.creditsAvailable
        overlayValue: block.creditsValue
        overlayColor: block.colors.credits

        labelColor: block.colors.label
        fillColor: block.modelRow ? block.pcolors.modelFill : block.pcolors.fill
        trackColor: block.colors.track
    }

    // 패널 모델 열: 1행 모델 이름, 2행 모델 주간 막대 (7d 줄과 같은 높이)
    Text {
        visible: block.modelColumn
        x: block.modelX
        y: block.row1Y
        width: block.modelWidth
        height: block.rowHeight
        text: block.modelLabel
        color: block.pcolors.modelValue
        font: block.modelLabelFont
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }
    UsageRow {
        visible: block.modelColumn
        x: block.modelX
        y: block.row2Y
        width: block.modelWidth
        height: block.rowHeight
        scaleFactor: block.s
        labelVisible: false
        barOffset: 0
        barWidth: block.modelBarWidth
        valueGap: block.valueGap
        valueWidth: block.modelValueWidth
        segments: block.modelSegments
        fontPixelSize: block.font.pixelSize
        valuePixelSize: block.valuePixelSize

        barValue: block.modelValue
        valueText: block.modelText
        paceValue: block.modelPace
        paceColor: block.colors.pace
        fillColor: block.pcolors.modelFill
        trackColor: block.colors.track
    }
}
