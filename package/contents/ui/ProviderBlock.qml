/*
 * 패널 위젯에서 provider 하나의 블록 (원본 classic-usage-widget의 <provider>-provider 슬롯).
 *
 * 왼쪽 끝 x=0이 막대 왼쪽 끝입니다 (원본 provider-row x=41 안의 위치).
 *   1행 y=5 : 5h 막대 + usage_line (7d만 있으면 7d)
 *   2행 y=28: 7d 막대 + usage_line (credits가 있으면 credits overlay + `$x.xx`,
 *             7d만 있고 패널 모델이 있으면 모델 주간 한도)
 *   패널 모델 열: 오른쪽 +3px, 1행 8칸 막대 w=87, 2행 `<모델> 12% · 4d` w=90
 *   막대 폭은 칸 수 × 11 - 1 (칸 수 = ceil(10 / provider 수)), 텍스트는 막대 +4px.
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

    // 기하와 글꼴 (CompactRepresentation이 공통으로 계산)
    property real s: 1
    property font font
    property int segments: 10
    property real barWidth: 109 * s
    property real valueGap: 4 * s
    property real valueWidth: 62 * s
    property real rowHeight: 13 * s
    property real labelWidth: 18 * s
    property real labelOffset: 28 * s   // 라벨 왼쪽 끝 → 막대 왼쪽 끝
    property string sessionLabel: "5h"
    property string weeklyLabel: "7d"

    // ---- 데이터 상태 ----
    readonly property var colors: Format.palette(dark)
    readonly property var pcolors: Format.providerColors(providerId, dark)
    readonly property var layoutState: Format.panelLayout(usage, providerId)
    readonly property bool weeklyOnly: layoutState.weeklyOnly
    readonly property bool sessionAvailable: Format.windowAvailable(usage, "session")
    readonly property bool creditsAvailable: Format.creditsAvailable(usage)
    readonly property string modelId: layoutState.modelId
    readonly property bool modelRow: layoutState.modelRow
    readonly property bool modelColumn: layoutState.modelColumn
    readonly property var model: Format.findModel(usage, modelId)
    readonly property string modelLabel: model && model.label ? model.label : modelId

    readonly property string sessionLine: Format.usageLine(usage, "session", usageDirection, nowSec, loading)
    readonly property string weeklyLine: Format.usageLine(usage, "weekly", usageDirection, nowSec, loading)
    readonly property string modelLine: Format.modelUsageLine(usage, modelId, usageDirection, nowSec, loading)
    readonly property string creditsLine: Format.creditsText(usage)

    readonly property real sessionValue: Format.windowDisplay(usage, "session", usageDirection)
    readonly property real weeklyValue: Format.windowDisplay(usage, "weekly", usageDirection)
    readonly property real creditsValue: Format.creditsDisplay(usage, usageDirection)
    readonly property real modelValue: Format.modelDisplay(usage, modelId, usageDirection)

    // ---- 기하 ----
    // provider가 하나이고 7d만 있으면 한 줄을 가운데(y=16)에 둡니다.
    readonly property bool singleRow: single && weeklyOnly && !modelRow
    // weekly 막대가 7d가 아닌 창(예: Codex 무료 요금제 30d)이면 공통 라벨 열과 맞지 않으므로
    // provider가 여럿일 때 블록 안에 자체 라벨을 둡니다.
    readonly property string ownWeeklyLabel: Format.weeklyLabel(usage, weeklyLabel)
    readonly property bool innerLabels: !single && (modelRow || ownWeeklyLabel !== weeklyLabel)
    readonly property real barX: innerLabels ? labelOffset : 0

    TextMetrics {
        id: modelMetrics
        font: block.font
        text: block.modelLabel + " 100% · 4.5d"
    }

    readonly property real modelWidth: Math.ceil(Math.max(90 * s, modelMetrics.advanceWidth + 2))
    readonly property real rowsWidth: barX + barWidth + valueGap
        + (modelRow ? Math.max(valueWidth, modelWidth) : valueWidth)
    readonly property real modelX: rowsWidth + 3 * s

    implicitWidth: modelColumn ? modelX + modelWidth : rowsWidth
    implicitHeight: 46 * s

    // 1행: 5h (7d만 있으면 7d)
    UsageRow {
        visible: !block.weeklyOnly || block.modelRow
        x: 0
        y: 5 * block.s
        width: block.barX + block.barWidth + block.valueGap + block.valueWidth
        height: block.rowHeight
        scaleFactor: block.s
        labelWidth: block.labelWidth
        labelVisible: block.innerLabels
        barOffset: block.barX
        barWidth: block.barWidth
        segments: block.segments
        valueGap: block.valueGap
        valueWidth: block.valueWidth
        fontPixelSize: block.font.pixelSize

        label: block.weeklyOnly ? block.ownWeeklyLabel : block.sessionLabel
        barValue: block.weeklyOnly ? block.weeklyValue : block.sessionValue
        // 원본: 5h 막대와 값은 session.available일 때만, weekly 막대는 항상
        barVisible: block.weeklyOnly || block.sessionAvailable
        valueVisible: block.weeklyOnly || block.sessionAvailable
        valueText: block.weeklyOnly && block.creditsAvailable ? block.creditsLine
                 : block.weeklyOnly ? block.weeklyLine : block.sessionLine
        overlayVisible: block.weeklyOnly && block.creditsAvailable
        overlayValue: block.creditsValue
        overlayColor: block.colors.credits

        labelColor: block.colors.label
        fillColor: block.pcolors.fill
        trackColor: block.colors.track
        valueColor: overlayVisible ? block.colors.credits : block.pcolors.value
    }

    // 2행: 7d (credits가 있으면 credits 막대 overlay + `$x.xx`)
    //      7d만 있고 패널 모델이 있으면 2행은 모델 주간 한도
    UsageRow {
        x: 0
        y: (block.singleRow ? 16 : 28) * block.s
        width: block.barX + block.barWidth + block.valueGap + valueWidth
        height: block.rowHeight
        scaleFactor: block.s
        labelWidth: block.labelWidth
        labelVisible: block.innerLabels
        barOffset: block.barX
        barWidth: block.barWidth
        segments: block.segments
        valueGap: block.valueGap
        valueWidth: block.modelRow ? block.modelWidth : block.valueWidth
        fontPixelSize: block.font.pixelSize

        label: block.ownWeeklyLabel
        barValue: block.modelRow ? block.modelValue : block.weeklyValue
        barVisible: true
        valueVisible: true
        valueText: block.modelRow ? block.modelLabel + " " + block.modelLine
                 : block.creditsAvailable ? block.creditsLine : block.weeklyLine
        overlayVisible: !block.modelRow && block.creditsAvailable
        overlayValue: block.creditsValue
        overlayColor: block.colors.credits

        labelColor: block.colors.label
        fillColor: block.modelRow ? block.pcolors.modelFill : block.pcolors.fill
        trackColor: block.colors.track
        valueColor: block.modelRow ? block.pcolors.modelValue
                  : overlayVisible ? block.colors.credits : block.pcolors.value
    }

    // 패널 모델 열 (원본 <model>-provider): 1행 8칸 막대, 2행 텍스트
    SegmentBar {
        visible: block.modelColumn
        x: block.modelX
        y: 5 * block.s
        width: 87 * block.s
        height: block.rowHeight
        segments: 8
        gap: block.s
        radius: 2 * block.s
        value: block.modelValue
        fillColor: block.pcolors.modelFill
        trackColor: block.colors.track
    }
    Text {
        visible: block.modelColumn
        x: block.modelX
        y: 28 * block.s
        width: block.modelWidth
        height: block.rowHeight
        text: block.modelLabel + " " + block.modelLine
        color: block.pcolors.modelValue
        font: block.font
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }
}
