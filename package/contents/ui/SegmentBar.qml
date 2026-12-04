/*
 * 원본 classic-usage-widget의 segmented progress 재현.
 *
 * - 칸 수 기본 10, 칸 간격(gap)은 반올림, 칸 폭은 내림 (원본 SegmentLayout).
 * - 채움은 막대 전체 길이 기준 픽셀 단위로 진행합니다. 그래서 6%처럼
 *   애매한 값은 첫 칸의 일부만 채워지고, 잘린 쪽 가장자리는 직각입니다.
 * - 각 칸은 corner radius로 둥글게 그립니다 (원본 스크린샷 모양).
 * - showTrack=false면 채움만 그립니다 (credits overlay처럼 track이 투명한 레이어).
 */
import QtQuick

import "../code/format.js" as Format

Item {
    id: bar

    // 0..100 (`.display` 값)
    property real value: 0
    property int segments: 10
    property real gap: 1
    property real radius: 2
    property color fillColor: "#D97757"
    property color trackColor: "#444444"
    property bool showTrack: true

    readonly property var layout: Format.segmentLayout(width, segments, gap)

    implicitWidth: 109
    implicitHeight: 13

    Repeater {
        model: bar.layout.count

        delegate: Item {
            id: cell

            required property int index

            x: cell.index * (bar.layout.segment + bar.layout.gap)
            width: bar.layout.segment
            height: bar.height

            Rectangle {
                anchors.fill: parent
                visible: bar.showTrack
                radius: Math.min(bar.radius, width / 2, height / 2)
                color: bar.trackColor
            }

            // 채움: 칸 크기의 둥근 사각형을 채운 폭만큼 잘라서 보여줍니다.
            Item {
                width: Format.segmentFillWidth(bar.layout, cell.index, bar.value)
                height: parent.height
                clip: true
                visible: width > 0

                Rectangle {
                    width: cell.width
                    height: cell.height
                    radius: Math.min(bar.radius, width / 2, height / 2)
                    color: bar.fillColor
                }
            }
        }
    }
}
