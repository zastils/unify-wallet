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

    palette.window: "#0f141a"
    palette.windowText: "#e8eef6"
    palette.base: "#111821"
    palette.alternateBase: "#1d2632"
    palette.text: "#e8eef6"
    palette.button: "#1b2430"
    palette.buttonText: "#e8eef6"
    palette.highlight: "#2eb8f2"
    palette.highlightedText: "#08111b"
    palette.placeholderText: "#7f8da0"

    property int currentPage: 0
    property color bg: "#0f141a"
    property color panel: "#171d26"
    property color panel2: "#1d2632"
    property color line: "#2a3442"
    property color text: "#e8eef6"
    property color muted: "#9aa8b7"
    property color accent: "#2eb8f2"
    property color good: "#53d18f"
    property color warn: "#f0c36a"
    property color danger: "#ff8d8d"

    function fmtAmount(v) {
        if (v === undefined || v === null) return "0.00"
        return Number(v).toLocaleString(Qt.locale(), 'f', 8).replace(/\.?0+$/,"").replace(/$/, function(m){ return m.indexOf('.')>=0 ? '' : '.00'; })
    }
    function fmt2(v) {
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
                    Image {
                        source: "unify.png"
                        width: 30; height: 30
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        mipmap: true
                    }
                    Column {
                        Layout.fillWidth: true
                        Text { text: "UNIFY"; color: accent; font.pixelSize: 22; font.bold: true; font.letterSpacing: 1 }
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
                            elide: Text.ElideRight
                            width: parent.width - 28
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: currentPage = modelData.idx }
                    }
                }

                Item { Layout.fillHeight: true }

                Rectangle {
                    Layout.fillWidth: true
                    height: 96
                    radius: 12
                    color: panel
                    border.color: line
                    Column {
                        anchors.centerIn: parent
                        spacing: 6
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: wallet.staking ? "Staking active" : (wallet.locked ? "Wallet locked" : "Staking off"); color: wallet.staking ? good : warn; font.pixelSize: 13; font.bold: true }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: (client.connections || 0) + " connections"; color: muted; font.pixelSize: 12 }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: (client.blocks || 0) > 0 ? "Block " + client.blocks : "Syncing..."; color: muted; font.pixelSize: 11 }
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

                    Rectangle {
                        id: menuBtn
                        radius: 8; color: menuArea.containsMouse ? "#1b2735" : "#162130"
                        border.color: line; height: 34; width: 88
                        Text { anchors.centerIn: parent; text: "Menu"; color: "#e8eef6"; font.pixelSize: 12 }
                        MouseArea {
                            id: menuArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                            onClicked: appMenu.open()
                        }
                        Menu {
                            id: appMenu
                            y: parent.height + 4
                            palette.window: "#171d26"
                            palette.windowText: "#e8eef6"
                            palette.text: "#e8eef6"
                            palette.base: "#171d26"
                            palette.highlight: "#2eb8f2"
                            palette.highlightedText: "#08111b"
                            background: Rectangle { implicitWidth: 180; color: "#171d26"; border.color: "#2a3442"; radius: 8 }
                            delegate: MenuItem {
                                id: mi
                                contentItem: Text {
                                    text: mi.text
                                    color: mi.highlighted ? "#08111b" : "#e8eef6"
                                    font.pixelSize: 13
                                    verticalAlignment: Text.AlignVCenter
                                    leftPadding: 8
                                }
                                background: Rectangle { color: mi.highlighted ? "#2eb8f2" : "transparent"; radius: 4 }
                            }
                            MenuItem { text: "Backup wallet..."; onTriggered: backupDialog.open() }
                            MenuItem { text: "Lock wallet"; onTriggered: wallet.lock() }
                            MenuSeparator {
                                contentItem: Rectangle { implicitHeight: 1; color: "#2a3442" }
                            }
                            MenuItem { text: "Console / Info"; onTriggered: consoleDialog.open() }
                            MenuItem { text: "About"; onTriggered: aboutDialog.open() }
                        }
                    }
                }
            }

            // Status banner
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: wallet.statusMessage && wallet.statusMessage.length > 0 ? 38 : 0
                visible: wallet.statusMessage && wallet.statusMessage.length > 0
                color: "#162130"
                border.color: "#29415f"
                Text {
                    anchors.centerIn: parent
                    text: wallet.statusMessage || ""
                    color: accent
                    font.pixelSize: 12
                }
            }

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
                                {name: "Available balance", value: fmt2(wallet.balance), unit: "UNIFY", color: text},
                                {name: "Stake", value: fmt2(wallet.stake), unit: "UNIFY", color: accent},
                                {name: "Unconfirmed", value: fmt2(wallet.unconfirmed), unit: "UNIFY", color: warn}
                            ]
                            delegate: Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 130
                                radius: 16
                                color: panel
                                border.color: line
                                Column {
                                    anchors.left: parent.left; anchors.leftMargin: 20
                                    anchors.right: parent.right; anchors.rightMargin: 20
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 10
                                    Text { text: modelData.name; color: muted; font.pixelSize: 13 }
                                    RowLayout {
                                        width: parent.width
                                        spacing: 8
                                        Text {
                                            text: modelData.value
                                            color: modelData.color
                                            font.pixelSize: 30
                                            font.bold: true
                                            fontSizeMode: Text.Fit
                                            minimumPixelSize: 18
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                        }
                                        Text { text: modelData.unit; color: muted; font.pixelSize: 13; Layout.alignment: Qt.AlignBottom }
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
                                        Column {
                                            Layout.fillWidth: true
                                            spacing: 3
                                            Text { text: (model.label && String(model.label).length > 0) ? model.label : (model.address || "Transaction"); color: text; font.pixelSize: 13; elide: Text.ElideRight; width: parent.width }
                                            Text { text: model.date ? Qt.formatDateTime(model.date, "yyyy-MM-dd hh:mm") : ""; color: muted; font.pixelSize: 11 }
                                        }
                                        Text { text: model.formattedAmount || ""; color: (String(model.formattedAmount||"").indexOf("-") >= 0) ? danger : good; font.pixelSize: 13; font.bold: true }
                                    }
                                }
                                Text {
                                    anchors.centerIn: parent
                                    visible: !parent.model || (parent.count !== undefined && parent.count === 0)
                                    text: "No transactions yet"
                                    color: muted; font.pixelSize: 14
                                }
                            }
                        }
                    }
                }

                // Send
                Rectangle {
                    radius: 16; color: panel; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 28; spacing: 16
                        Text { text: "Send UNIFY"; color: text; font.pixelSize: 22; font.bold: true }
                        Text { text: "Send coins to a Unify address. Wallet must be unlocked."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }

                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            columnSpacing: 16
                            rowSpacing: 14

                            Text { text: "Pay to"; color: muted; font.pixelSize: 13 }
                            TextField {
                                id: sendAddress
                                Layout.fillWidth: true
                                placeholderText: "U... address"
                                placeholderTextColor: "#6f7f92"
                                color: "#e8eef6"
                                selectionColor: "#2eb8f2"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#111821"; border.color: sendAddress.activeFocus ? accent : line }
                                padding: 10
                                selectByMouse: true
                            }

                            Text { text: "Label"; color: muted; font.pixelSize: 13 }
                            TextField {
                                id: sendLabel
                                Layout.fillWidth: true
                                placeholderText: "Optional label"
                                placeholderTextColor: "#6f7f92"
                                color: "#e8eef6"
                                selectionColor: "#2eb8f2"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#111821"; border.color: sendLabel.activeFocus ? accent : line }
                                padding: 10
                                selectByMouse: true
                            }

                            Text { text: "Amount"; color: muted; font.pixelSize: 13 }
                            TextField {
                                id: sendAmount
                                Layout.preferredWidth: 260
                                placeholderText: "0.00"
                                placeholderTextColor: "#6f7f92"
                                color: "#e8eef6"
                                selectionColor: "#2eb8f2"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#111821"; border.color: sendAmount.activeFocus ? accent : line }
                                padding: 10
                                selectByMouse: true
                                validator: DoubleValidator { bottom: 0; decimals: 8 }
                            }
                        }

                        RowLayout {
                            spacing: 12
                            Button {
                                text: "Send"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#2f6fb0" : accent }
                                contentItem: Text { text: parent.text; color: "#08111b"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: {
                                    var res = wallet.sendToAddress(sendAddress.text.trim(), sendAmount.text.trim(), sendLabel.text)
                                    if (String(res).indexOf("sent") >= 0 || String(res).indexOf("Sent") >= 0) {
                                        sendAddress.text = ""; sendAmount.text = ""; sendLabel.text = ""
                                    }
                                }
                            }
                            Button {
                                text: "Clear"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#263141" : "#1b2430"; border.color: line }
                                contentItem: Text { text: parent.text; color: text; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { sendAddress.text = ""; sendAmount.text = ""; sendLabel.text = "" }
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }

                // Receive
                Rectangle {
                    radius: 16; color: panel; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 28; spacing: 16
                        Text { text: "Receive UNIFY"; color: text; font.pixelSize: 22; font.bold: true }
                        Text { text: "Share a receiving address. Generate a new one for each payment if you want better privacy."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 72
                            radius: 12
                            color: "#111821"
                            border.color: line
                            RowLayout {
                                anchors.fill: parent; anchors.margins: 14; spacing: 12
                                Column { Layout.fillWidth: true; spacing: 4
                                    Text { text: "Current receive address"; color: muted; font.pixelSize: 11 }
                                    Text { text: wallet.receiveAddress || "No address yet — generate one"; color: text; font.pixelSize: 14; font.family: "monospace"; elide: Text.ElideMiddle; wrapMode: Text.NoWrap; Layout.fillWidth: true }
                                }
                                Button {
                                    text: "Copy"
                                    padding: 10
                                    background: Rectangle { radius: 8; color: parent.down ? "#263141" : "#1b2430"; border.color: line }
                                    contentItem: Text { text: parent.text; color: text; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                    onClicked: wallet.copyReceiveAddress()
                                }
                                Button {
                                    text: "New address"
                                    padding: 10
                                    background: Rectangle { radius: 8; color: parent.down ? "#2f6fb0" : accent }
                                    contentItem: Text { text: parent.text; color: "#08111b"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                    onClicked: wallet.newAddress("Receive")
                                }
                            }
                        }

                        Text { text: "Your addresses"; color: muted; font.pixelSize: 13 }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 10
                            color: "#111821"
                            border.color: line
                            ListView {
                                anchors.fill: parent; anchors.margins: 8
                                clip: true
                                model: typeof addresses !== "undefined" ? addresses : null
                                spacing: 4
                                delegate: Rectangle {
                                    width: ListView.view.width
                                    height: 44
                                    radius: 8
                                    color: "transparent"
                                    RowLayout {
                                        anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                                        Text { text: (model.label && String(model.label).length > 0) ? model.label : "(no label)"; color: muted; font.pixelSize: 12; Layout.preferredWidth: 180; elide: Text.ElideRight }
                                        Text { text: model.address || ""; color: text; font.pixelSize: 12; font.family: "monospace"; Layout.fillWidth: true; elide: Text.ElideMiddle }
                                    }
                                    MouseArea { anchors.fill: parent; onClicked: { sendAddress.text = model.address || ""; currentPage = 1 } }
                                }
                                Text { anchors.centerIn: parent; visible: !parent.model || parent.count === 0; text: "No receive addresses found"; color: muted; font.pixelSize: 13 }
                            }
                        }
                    }
                }

                // Transactions
                Rectangle {
                    radius: 16; color: panel; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 22; spacing: 12
                        Text { text: "Transactions"; color: text; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            model: transactions
                            spacing: 6
                            delegate: Rectangle {
                                width: ListView.view.width
                                height: 60
                                radius: 10
                                color: panel2
                                RowLayout {
                                    anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
                                    Column { Layout.fillWidth: true; spacing: 3
                                        Text { text: (model.label && String(model.label).length > 0) ? model.label : (model.address || "Transaction"); color: text; font.pixelSize: 13; elide: Text.ElideRight; width: parent.width }
                                        Text { text: (model.date ? Qt.formatDateTime(model.date, "yyyy-MM-dd hh:mm") : "") + (model.address ? "  •  " + model.address : ""); color: muted; font.pixelSize: 11; elide: Text.ElideMiddle; width: parent.width }
                                    }
                                    Text { text: model.formattedAmount || ""; color: (String(model.formattedAmount||"").indexOf("-") >= 0) ? danger : good; font.pixelSize: 14; font.bold: true }
                                }
                            }
                            Text { anchors.centerIn: parent; visible: !parent.model || (parent.count !== undefined && parent.count === 0); text: "No transactions yet"; color: muted; font.pixelSize: 14 }
                        }
                    }
                }

                // Network
                Rectangle {
                    radius: 16; color: panel; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 28; spacing: 14
                        Text { text: "Network"; color: text; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        GridLayout {
                            columns: 2; columnSpacing: 24; rowSpacing: 12
                            Text { text: "Connections"; color: muted; font.pixelSize: 14 }
                            Text { text: String(client.connections || 0); color: text; font.pixelSize: 14; font.bold: true }
                            Text { text: "Blocks"; color: muted; font.pixelSize: 14 }
                            Text { text: String(client.blocks || 0); color: text; font.pixelSize: 14; font.bold: true }
                            Text { text: "Version"; color: muted; font.pixelSize: 14 }
                            Text { text: client.version || ""; color: text; font.pixelSize: 14; font.bold: true }
                            Text { text: "Staking"; color: muted; font.pixelSize: 14 }
                            Text { text: wallet.staking ? "Active" : (wallet.locked ? "Locked" : "Inactive"); color: wallet.staking ? good : warn; font.pixelSize: 14; font.bold: true }
                            Text { text: "Balance"; color: muted; font.pixelSize: 14 }
                            Text { text: fmt2(wallet.balance) + " UNIFY"; color: text; font.pixelSize: 14; font.bold: true }
                        }

                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        Text { text: "Wallet lock"; color: text; font.pixelSize: 16; font.bold: true }
                        RowLayout {
                            spacing: 10
                            TextField {
                                id: passField
                                Layout.preferredWidth: 320
                                placeholderText: "Passphrase"
                                placeholderTextColor: "#6f7f92"
                                echoMode: TextInput.Password
                                color: "#e8eef6"
                                selectionColor: "#2eb8f2"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#111821"; border.color: passField.activeFocus ? accent : line }
                                padding: 10
                                selectByMouse: true
                            }
                            Button {
                                text: "Unlock for staking"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#2f6fb0" : accent }
                                contentItem: Text { text: parent.text; color: "#08111b"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { wallet.unlock(passField.text, true); passField.text = "" }
                            }
                            Button {
                                text: "Lock"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#263141" : "#1b2430"; border.color: line }
                                contentItem: Text { text: parent.text; color: text; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: wallet.lock()
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
            }
        }
    }

    Dialog {
        id: aboutDialog
        title: "About Unify Wallet"
        palette.window: "#171d26"
        palette.windowText: "#e8eef6"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: 460
        standardButtons: Dialog.Ok
        background: Rectangle { color: "#171d26"; border.color: "#2a3442"; radius: 12 }
        contentItem: Column {
            spacing: 10
            padding: 8
            Text { text: "Unify Wallet"; color: "#2eb8f2"; font.pixelSize: 22; font.bold: true }
            Text { text: wallet && wallet.aboutText ? "" : "" ; visible: false }
            Text {
                width: 400
                wrapMode: Text.WordWrap
                color: "#e8eef6"
                font.pixelSize: 13
                text: "Modern Qt/QML interface for the Unify network.\n\nVersion: " + (client.version || "unknown") + "\n\nBack up your wallet regularly and keep the backup offline."
            }
        }
    }

    Dialog {
        id: consoleDialog
        title: "Console / Info"
        palette.window: "#171d26"
        palette.windowText: "#e8eef6"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: 560
        standardButtons: Dialog.Close
        background: Rectangle { color: "#171d26"; border.color: "#2a3442"; radius: 12 }
        contentItem: ColumnLayout {
            spacing: 10
            width: 520
            Text { text: "Wallet / network info"; color: "#2eb8f2"; font.pixelSize: 18; font.bold: true }
            Text { text: "Connections: " + (client.connections || 0); color: "#e8eef6"; font.pixelSize: 13 }
            Text { text: "Blocks: " + (client.blocks || 0); color: "#e8eef6"; font.pixelSize: 13 }
            Text { text: "Version: " + (client.version || ""); color: "#e8eef6"; font.pixelSize: 13 }
            Text { text: "Balance: " + Number(wallet.balance || 0).toLocaleString(Qt.locale(), 'f', 8) + " UNIFY"; color: "#e8eef6"; font.pixelSize: 13 }
            Text { text: "Staking: " + (wallet.staking ? "active" : (wallet.locked ? "locked" : "inactive")); color: "#e8eef6"; font.pixelSize: 13 }
            Text { text: "Receive address: " + (wallet.receiveAddress || ""); color: "#9aa8b7"; font.pixelSize: 12; wrapMode: Text.WrapAnywhere; Layout.fillWidth: true }
            Rectangle { Layout.fillWidth: true; height: 1; color: "#2a3442" }
            Text { text: "Full RPC console can be wired next (same core RPC backend)."; color: "#9aa8b7"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
        }
    }

    Dialog {
        id: backupDialog
        title: "Backup wallet"
        palette.window: "#171d26"
        palette.windowText: "#e8eef6"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: 520
        standardButtons: Dialog.Cancel
        background: Rectangle { color: "#171d26"; border.color: "#2a3442"; radius: 12 }
        contentItem: ColumnLayout {
            spacing: 12
            width: 480
            Text { text: "Save a backup copy of wallet.dat"; color: "#e8eef6"; font.pixelSize: 14; font.bold: true }
            Text { text: "Choose a path (local folder or mounted USB)."; color: "#9aa8b7"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            TextField {
                id: backupPath
                Layout.fillWidth: true
                placeholderText: "/home/zastil/wallet-backup.dat"
                placeholderTextColor: "#6f7f92"
                color: "#e8eef6"
                selectionColor: "#2eb8f2"
                selectedTextColor: "#08111b"
                background: Rectangle { radius: 8; color: "#111821"; border.color: backupPath.activeFocus ? "#2eb8f2" : "#2a3442" }
                padding: 10
                selectByMouse: true
            }
            RowLayout {
                spacing: 10
                Button {
                    text: "Save backup"
                    padding: 10
                    background: Rectangle { radius: 8; color: parent.down ? "#2279a8" : "#2eb8f2" }
                    contentItem: Text { text: parent.text; color: "#08111b"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: { wallet.backupWallet(backupPath.text); backupDialog.close() }
                }
                Button {
                    text: "Cancel"
                    padding: 10
                    background: Rectangle { radius: 8; color: "#1b2430"; border.color: "#2a3442" }
                    contentItem: Text { text: parent.text; color: "#e8eef6"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: backupDialog.close()
                }
            }
        }
    }
}
