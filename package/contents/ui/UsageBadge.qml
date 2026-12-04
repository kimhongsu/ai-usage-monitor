/*
 * 원본 claude-tray-icon 재현: #D97757 사각형 위에 경고 단계 색을 opacity로 겹치고,
 * 흰색 bold 숫자를 그립니다.
 *
 * - 색 단계: 50→70 #D08540, 70→85 #CC8C20, 85→95 #C45020, 95→100 #B82020
 *   (레이어 표시는 headline 기준, opacity는 5h 사용량 기준. 원본 테마 그대로)
 * - 숫자: headline.display(정수 반올림). 1자리/2자리/3자리에 따라 글꼴 50/42/30 (64px 기준)
 * - credits가 있으면 잔액 정수 (1000 이상은 `1.5k`)
 * - 로딩/오류/데이터 없음: 숫자 없이 색 사각형만 (원본과 동일)
 */
import QtQuick

import org.kde.kirigami as Kirigami

import "../code/format.js" as Format

Item {
    id: badge

    property var usage: null
    property bool loading: false
    property string usageDirection: "used"

    readonly property var badgeState: Format.badgeState(usage, loading, usageDirection)
    readonly property real side: Math.min(width, height)

    implicitWidth: 16
    implicitHeight: 16

    Item {
        id: square
        anchors.centerIn: parent
        width: badge.side
        height: badge.side

        Rectangle {
            anchors.fill: parent
            radius: badge.side / 64
            color: badge.badgeState.base
        }

        Repeater {
            model: badge.badgeState.layers

            delegate: Rectangle {
                required property var modelData

                anchors.fill: parent
                radius: badge.side / 64
                color: modelData.color
                opacity: modelData.opacity
                visible: modelData.opacity > 0
            }
        }

        Text {
            anchors.fill: parent
            visible: text.length > 0
            text: badge.badgeState.text
            color: "#FFFFFF"
            font.family: Kirigami.Theme.defaultFont.family
            font.weight: Font.Bold
            font.pixelSize: Math.max(1, badge.side * badge.badgeState.fontRatio)
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
        }
    }
}
