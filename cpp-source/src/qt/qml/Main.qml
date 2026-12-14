import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

ApplicationWindow {
    id: window
    visible: true
    width: 1180
    height: 760
    minimumWidth: 980
    minimumHeight: 640
    title: "Unify Wallet"
    color: "#0f141a"

    property int currentPage: 0
    property color bg: "#0f141a"
    property color panel: "#171d26"
    property color panel2: "#1d2632"
    property color line: "#2a3442"
    property color text: "#e8eef6"
    property color muted: "#9aa8b7"
    property color accent: "#4ea1ff"
    property color good: "#53d18f"
    property color warn: "#f0c36a"

    function fmtAmount(v) {
        if (v === undefined || v === null) return "0.00"
        return Number(v).toLocaleString(Qt.locale(), 'f', 2)
    }

    Rectangle { anchors.fill: parent; color: bg }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Sidebar
        Rectangle {
            Layout.preferredWidth: 240
            Layout.fillHeight: true
            color: "#121820"
            border.color: line

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 20
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    Rectangle {
                        width: 42; height: 42; radius: 12
                        color: "#1b2a3b"
                        border.color: "#2f4d6f"
                        Text { anchors.centerIn: parent; text: "U"; color: accent; font.pixelSize: 22; font.bold: true }
                    }
                    Column {
                        Layout.fillWidth: true
                        Text { text: "UNIFY"; color: text; font.pixelSize: 22; font.bold: true; font.letterSpacing: 1 }
                        Text { text: "Wallet"; color: muted; font.pixelSize: 12 }
                    }
                }

                Item { height: 16 }

                Repeater {
                    model: [
                        {label: "Overview", idx: 0},
                        {label: "Send", idx: 1},
                        {label: "Receive", idx: 2},
                        {label: "Transactions", idx: 3},
                        {label: "Network", idx: 4}
                    ]
                    delegate: Rectangle {
                        Layout.fillWidth: true
                        height: 44
                        radius: 10
                        color: currentPage === modelData.idx ? "#1b2735" : "transparent"
                        border.color: currentPage === modelData.idx ? "#2d4765" : "transparent"
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: 14
                            text: modelData.label
                            color: currentPage === modelData.idx ? text : muted
                            font.pixelSize: 14
                            font.weight: currentPage === modelData.idx ? Font.DemiBold : Font.Normal
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: currentPage = modelData.idx }
                    }
                }

                Item { Layout.fillHeight: true }

                Rectangle {
                    Layout.fillWidth: true
                    height: 84
                    radius: 12
                    color: panel
                    border.color: line
                    Column {
                        anchors.centerIn: parent
                        spacing: 6
                        Text { text: wallet.staking ? "Staking active" : "Staking off"; color: wallet.staking ? good : warn; font.pixelSize: 13; font.bold: true }
                        Text { text: (client.connections || 0) + " connections"; color: muted; font.pixelSize: 12 }
                    }
                }
            }
        }

        // Main content
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Top bar
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 72
                color: "#121820"
                border.color: line
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 28
                    anchors.rightMargin: 28
                    Text { text: ["Overview","Send","Receive","Transactions","Network"][currentPage]; color: text; font.pixelSize: 24; font.bold: true }
                    Item { Layout.fillWidth: true }
                    Rectangle {
                        radius: 999; color: "#162130"; border.color: "#29415f"; height: 34; width: statusRow.implicitWidth + 24
                        Row { id: statusRow; anchors.centerIn: parent; spacing: 8
                            Rectangle { width: 8; height: 8; radius: 4; color: (client.connections||0) > 0 ? good : warn; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: (client.connections||0) > 0 ? "Connected" : "No peers"; color: muted; font.pixelSize: 12 }
                        }
                    }
                    Rectangle {
                        radius: 999; color: "#162130"; border.color: line; height: 34; width: blk.implicitWidth + 24
                        Text { id: blk; anchors.centerIn: parent; text: "Block " + (client.blocks || 0); color: muted; font.pixelSize: 12 }
                    }
                }
            }

            // Page stack
            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.margins: 28
                currentIndex: currentPage

                // Overview
                ColumnLayout {
                    spacing: 20
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 18
                        Repeater {
                            model: [
                                {name: "Available balance", value: fmtAmount(wallet.balance), unit: "UNIFY", color: text},
                                {name: "Stake", value: fmtAmount(wallet.stake), unit: "UNIFY", color: accent},
                                {name: "Unconfirmed", value: fmtAmount(wallet.unconfirmed), unit: "UNIFY", color: warn}
                            ]
                            delegate: Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 130
                                radius: 16
                                color: panel
                                border.color: line
                                Column {
                                    anchors.left: parent.left; anchors.leftMargin: 22
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 10
                                    Text { text: modelData.name; color: muted; font.pixelSize: 13 }
                                    Row { spacing: 8
                                        Text { text: modelData.value; color: modelData.color; font.pixelSize: 34; font.bold: true }
                                        Text { text: modelData.unit; color: muted; font.pixelSize: 14; anchors.baseline: parent.children[0].baseline }
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 16
                        color: panel
                        border.color: line
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 22
                            spacing: 12
                            Text { text: "Recent transactions"; color: text; font.pixelSize: 18; font.bold: true }
                            Rectangle { Layout.fillWidth: true; height: 1; color: line }
                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                model: transactions
                                spacing: 6
                                delegate: Rectangle {
                                    width: ListView.view.width
                                    height: 56
                                    radius: 10
                                    color: panel2
                                    RowLayout {
                                        anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
                                        Text { text: model.display || model.date || "Transaction"; color: text; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                        Text { text: model.amount || ""; color: (String(model.amount||"").indexOf("-") === 0) ? "#ff8d8d" : good; font.pixelSize: 13; font.bold: true }
                                    }
                                }
                                Text {
                                    anchors.centerIn: parent
                                    visible: parent.count === 0
                                    text: "No transactions yet"
                                    color: muted; font.pixelSize: 14
                                }
                            }
                        }
                    }
                }

                // Send (placeholder wired later)
                Rectangle { radius: 16; color: panel; border.color: line
                    Column { anchors.centerIn: parent; spacing: 10
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Send"; color: text; font.pixelSize: 28; font.bold: true }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Send form will be wired to WalletModel.sendCoins()."; color: muted; font.pixelSize: 14 }
                    }
                }
                // Receive
                Rectangle { radius: 16; color: panel; border.color: line
                    Column { anchors.centerIn: parent; spacing: 10
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Receive"; color: text; font.pixelSize: 28; font.bold: true }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Address list will be wired to AddressTableModel."; color: muted; font.pixelSize: 14 }
                    }
                }
                // Transactions
                Rectangle { radius: 16; color: panel; border.color: line
                    Column { anchors.centerIn: parent; spacing: 10
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Transactions"; color: text; font.pixelSize: 28; font.bold: true }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Full history will be wired to TransactionTableModel."; color: muted; font.pixelSize: 14 }
                    }
                }
                // Network
                Rectangle { radius: 16; color: panel; border.color: line
                    ColumnLayout { anchors.fill: parent; anchors.margins: 24; spacing: 14
                        Text { text: "Network"; color: text; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        GridLayout { columns: 2; columnSpacing: 24; rowSpacing: 10
                            Text { text: "Connections"; color: muted; font.pixelSize: 14 } ; Text { text: String(client.connections || 0); color: text; font.pixelSize: 14; font.bold: true }
                            Text { text: "Blocks"; color: muted; font.pixelSize: 14 } ; Text { text: String(client.blocks || 0); color: text; font.pixelSize: 14; font.bold: true }
                            Text { text: "Version"; color: muted; font.pixelSize: 14 } ; Text { text: client.version || ""; color: text; font.pixelSize: 14; font.bold: true }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
            }
        }
    }
}
