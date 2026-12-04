/*
 * 원본 classic-usage-widget 한 줄: 라벨(`5h`/`7d`) + 10칸 막대 + usage_line 텍스트.
 *
 * 원본 px 기준(높이 46): 라벨 x=13 w=18, 막대 x=41 w=109 h=13, 텍스트는 막대 +4px, w=62.
 * 이 컴포넌트는 라벨 왼쪽 끝을 x=0으로 두고, 열 폭은 부모(CompactRepresentation)가
 * 정해 줍니다. 그래서 여러 줄의 막대와 텍스트 열이 정확히 맞춰집니다.
 */
import QtQuick

import org.kde.kirigami as Kirigami

Item {
    id: row

    // 원본 px → 실제 px 배율 (패널 높이 / 46)
    property real scaleFactor: 1

    // 열 폭 (실제 px)
    property real labelWidth: 18 * scaleFactor
    property real barOffset: 28 * scaleFactor      // 라벨 왼쪽 끝 → 막대 왼쪽 끝 (원본 41 - 13)
    property real barWidth: 109 * scaleFactor
    property real valueGap: 4 * scaleFactor
    property real valueWidth: 62 * scaleFactor

    property string label: ""
    property bool labelVisible: true

    property real barValue: 0
    property bool barVisible: true
    property int segments: 10

    // credits처럼 track 없이 막대 위에 겹쳐 그리는 레이어
    property bool overlayVisible: false
    property real overlayValue: 0
    property color overlayColor: "#F5A623"

    property string valueText: ""
    property bool valueVisible: true

    property color labelColor: "#888888"
    property color fillColor: "#D97757"
    property color trackColor: "#444444"
    property color valueColor: "#F09A7A"

    property real fontPixelSize: 12 * scaleFactor

    implicitWidth: barOffset + barWidth + valueGap + valueWidth
    implicitHeight: 13 * scaleFactor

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

    Text {
        id: valueLabel
        visible: row.valueVisible
        x: row.barOffset + row.barWidth + row.valueGap
        width: row.valueWidth
        height: row.height
        text: row.valueText
        color: row.valueColor
        font.family: Kirigami.Theme.defaultFont.family
        font.pixelSize: Math.max(1, row.fontPixelSize)
        font.weight: Font.Medium
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
    }
}
