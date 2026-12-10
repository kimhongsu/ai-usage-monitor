/*
 * 패널 한 줄: 라벨(`5h`/`7d`) + 막대 + 값(`12%`) + 남은 시간(`2.5h`).
 *
 * 라벨 왼쪽 끝이 x=0이고, 막대는 barOffset에서 시작합니다. 값은 막대 오른쪽
 * valueGap 뒤에 막대 채움 색으로 쓰고, 남은 시간은 값 열 뒤 timeGap에 라벨 글꼴로 씁니다.
 * 열 폭은 부모가 정해 주므로 여러 줄의 막대, 값, 남은 시간이 정확히 맞춰집니다.
 * paceValue(0..100, 없으면 -1)가 있으면 균등 사용 기준선을 막대 위 세로 점선으로 긋습니다.
 */
import QtQuick

import org.kde.kirigami as Kirigami

Item {
    id: row

    // 원본 px → 실제 px 배율 (패널 높이 / 46)
    property real scaleFactor: 1

    // 열 폭 (실제 px)
    property real labelWidth: 18 * scaleFactor
    property real barOffset: 21 * scaleFactor      // 라벨 왼쪽 끝 → 막대 왼쪽 끝
    property real barWidth: 109 * scaleFactor
    property real valueGap: 3 * scaleFactor
    property real valueWidth: 40 * scaleFactor
    // 값 열 안의 정렬. 오른쪽이면 여러 줄의 `%`가 맞고 남은 시간 열이 바로 붙습니다.
    property int valueAlignment: Text.AlignLeft
    property real timeGap: 2 * scaleFactor
    property real timeWidth: 0

    property string label: ""
    property bool labelVisible: true

    property real barValue: 0
    property bool barVisible: true
    property int segments: 10

    // credits처럼 track 없이 막대 위에 겹쳐 그리는 레이어
    property bool overlayVisible: false
    property real overlayValue: 0
    property color overlayColor: "#F5A623"

    // 균등 사용 기준선 (`.display`와 같은 방향의 %), -1이면 없음
    property real paceValue: -1
    property color paceColor: "#000000"

    property string valueText: ""
    property bool valueVisible: true

    property string timeText: ""
    property color timeColor: labelColor

    property color labelColor: "#888888"
    property color fillColor: "#D97757"
    property color trackColor: "#444444"
    // 값 글자색: 기본은 막대 채움 색 (credits overlay면 credits 색)
    property color valueColor: overlayVisible ? overlayColor : fillColor

    property real fontPixelSize: 12 * scaleFactor
    property real valuePixelSize: 13 * scaleFactor

    implicitWidth: barOffset + barWidth + valueGap + valueWidth + (timeWidth > 0 ? timeGap + timeWidth : 0)
    implicitHeight: 17 * scaleFactor

    Text {
        id: labelText
        visible: row.labelVisible
        x: 0
        width: row.labelWidth
        height: row.height
        text: row.label
        color: row.labelColor
        font.family: Kirigami.Theme.defaultFont.family
        font.pixelSize: Math.max(1, row.fontPixelSize)
        font.weight: Font.Medium
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }

    SegmentBar {
        id: track
        visible: row.barVisible
        x: row.barOffset
        width: row.barWidth
        height: row.height
        segments: row.segments
        gap: row.scaleFactor
        radius: 2 * row.scaleFactor
        value: row.barValue
        fillColor: row.fillColor
        trackColor: row.trackColor
    }

    SegmentBar {
        id: overlay
        visible: row.overlayVisible
        x: row.barOffset
        width: row.barWidth
        height: row.height
        segments: row.segments
        gap: track.gap
        radius: track.radius
        value: row.overlayValue
        fillColor: row.overlayColor
        showTrack: false
    }

    // 균등 사용 기준선: 막대 높이의 세로 점선
    Item {
        id: paceLine
        readonly property real lineWidth: Math.max(1, Math.round(2 * row.scaleFactor))
        readonly property real dash: Math.max(1, Math.round(2 * row.scaleFactor))
        readonly property real dashGap: Math.max(1, Math.round(2 * row.scaleFactor))
        readonly property int dashCount: Math.max(1, Math.floor((row.height + dashGap) / (dash + dashGap)))
        readonly property real extent: track.layout.extent
        readonly property real centerX: Math.round(Math.max(0, Math.min(100, row.paceValue)) / 100 * extent)

        visible: row.barVisible && row.paceValue >= 0
        x: row.barOffset + Math.max(0, Math.min(extent - lineWidth, centerX - Math.floor(lineWidth / 2)))
        y: Math.round((row.height - (dashCount * dash + (dashCount - 1) * dashGap)) / 2)
        width: lineWidth
        height: row.height - 2 * y

        Repeater {
            model: paceLine.dashCount
            delegate: Rectangle {
                required property int index
                y: index * (paceLine.dash + paceLine.dashGap)
                width: paceLine.lineWidth
                height: paceLine.dash
                color: row.paceColor
            }
        }
    }

    Text {
        id: valueLabel
        visible: row.valueVisible
        // 칸 폭 내림으로 실제 막대 끝(layout.extent)이 barWidth보다 짧을 수 있어 그 끝에 붙입니다.
        x: row.barOffset + track.layout.extent + row.valueGap
        width: row.valueWidth
        height: row.height
        text: row.valueText
        color: row.valueColor
        font.family: Kirigami.Theme.defaultFont.family
        font.pixelSize: Math.max(1, row.valuePixelSize)
        font.weight: Font.Bold
        horizontalAlignment: row.valueAlignment
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }

    Text {
        id: timeLabel
        visible: row.valueVisible && row.timeText !== "" && row.timeWidth > 0
        x: valueLabel.x + row.valueWidth + row.timeGap
        width: row.timeWidth
        height: row.height
        text: row.timeText
        color: row.timeColor
        font: labelText.font
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }
}
