/*
 * 원본 <provider>-tray-icon 재현: 사각형 몇 겹 위에 bold 숫자를 그립니다.
 *
 * 모양과 색은 format.js PROVIDERS 표의 badge 항목(provider id로 조회)이 정합니다.
 * - style "steps"  : 기본색 사각형 위에 경고 단계 색을 opacity로 겹침
 * - style "outline": 테두리 사각형 + 안쪽 사각형, 높은 사용량에서 색을 뒤집음
 * - 숫자: headline.display(정수 반올림). 1자리/2자리/3자리에 따라 글꼴 50/42/30 (64px 기준)
 * - credits가 있으면 잔액 정수 (1000 이상은 `1.5k`)
 * - 로딩/오류/데이터 없음: 숫자 대신 provider의 placeholder 글자(없으면 사각형만)
 */
import QtQuick

import org.kde.kirigami as Kirigami

import "../code/format.js" as Format

Item {
    id: badge

    property string providerId: ""
    property var usage: null
    property bool loading: false
    property string usageDirection: "used"

    readonly property var badgeState: Format.badgeState(usage, loading, usageDirection, providerId)
    readonly property real side: Math.min(width, height)
    readonly property real unit: side / 64

    implicitWidth: 16
    implicitHeight: 16

    Item {
        id: square
        anchors.centerIn: parent
        width: badge.side
        height: badge.side

        Repeater {
            model: badge.badgeState.rects

            delegate: Rectangle {
                required property var modelData

                x: modelData.inset * badge.unit
                y: x
                width: badge.side - 2 * x
                height: width
                radius: modelData.radius * badge.unit
                color: modelData.color
                opacity: modelData.opacity
                visible: modelData.opacity > 0
            }
        }

        Text {
            anchors.fill: parent
            visible: text.length > 0
            text: badge.badgeState.text
            color: badge.badgeState.textColor
            font.family: Kirigami.Theme.defaultFont.family
            font.weight: Font.Bold
            font.pixelSize: Math.max(1, badge.side * badge.badgeState.fontRatio)
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }
    }
}
