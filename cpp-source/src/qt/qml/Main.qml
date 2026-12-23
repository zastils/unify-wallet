import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

ApplicationWindow {
    id: window
    visible: true
    width: 1180
    height: 760
    minimumWidth: compact ? 320 : 980
    minimumHeight: compact ? 480 : 640
    title: "Unify Wallet"
    color: bg

    palette.window: "#0b1118"
    palette.windowText: "#8fd3ee"
    palette.base: "#101a24"
    palette.alternateBase: "#182333"
    palette.text: "#8fd3ee"
    palette.button: "#182333"
    palette.buttonText: "#8fd3ee"
    palette.highlight: "#1fb6e6"
    palette.highlightedText: "#06131a"
    palette.placeholderText: "#7f93aa"
    palette.mid: "#22344a"
    palette.dark: "#0b1118"
    palette.light: "#5fd4ff"

    property int currentPage: 1
    property bool compact: width < 760 || height < 560
    property bool showDebug: false
    property color bg: "#0b1118"
    property color panel: "#121b26"
    property color panel2: "#182333"
    property color line: "#22344a"
    property color textColor: "#8fd3ee"
    property color muted: "#93a7bf"
    property color accent: "#1fb6e6"
    property color accent2: "#5fd4ff"
    property color good: "#45d39a"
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
            visible: !compact
            Layout.preferredWidth: compact ? 0 : 240
            Layout.fillHeight: true
            color: "#0e1722"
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
                        width: 28; height: 28
                        sourceSize.width: 28
                        sourceSize.height: 28
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }
                    Column {
                        Layout.fillWidth: true
                        Text { text: "UNIFY"; color: accent; font.pixelSize: 22; font.bold: true; font.letterSpacing: 1 }
                        Text { text: "Wallet"; color: muted; font.pixelSize: 12 }
                    }
                }

                Item { height: 8 }

                Rectangle {
                    id: menuBtn
                    Layout.fillWidth: true
                    radius: 10; color: menuArea.containsMouse ? "#13283a" : "#102030"
                    border.color: line; height: 40
                    Text { anchors.verticalCenter: parent.verticalCenter; anchors.left: parent.left; anchors.leftMargin: 14; text: "Menu"; color: "#d7effb"; font.pixelSize: 13 }
                    Text { anchors.verticalCenter: parent.verticalCenter; anchors.right: parent.right; anchors.rightMargin: 14; text: "▾"; color: muted; font.pixelSize: 12 }
                    MouseArea {
                        id: menuArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                        onClicked: appMenu.popup()
                    }
                    Menu {
                        id: appMenu
                        x: 0
                        y: parent.height + 4
                        palette.window: "#121b26"
                        palette.windowText: "#d7effb"
                        palette.text: "#d7effb"
                        palette.base: "#121b26"
                        palette.highlight: "#1fb6e6"
                        palette.highlightedText: "#06131a"
                        background: Rectangle { implicitWidth: 280; color: "#121b26"; border.color: "#1f5670"; radius: 10 }
                        delegate: MenuItem {
                            id: mi
                            implicitHeight: 56
                            implicitWidth: 260
                            contentItem: Text {
                                text: mi.text
                                color: mi.highlighted ? "#06131a" : "#eaf6ff"
                                font.pixelSize: 18
                                font.weight: Font.Medium
                                verticalAlignment: Text.AlignVCenter
                                leftPadding: 14
                            }
                            background: Rectangle { color: mi.highlighted ? "#1fb6e6" : "#121b26"; radius: 4 }
                        }
                        MenuItem { text: "Backup wallet..."; onTriggered: backupDialog.open() }
                        MenuSeparator { contentItem: Rectangle { implicitHeight: 1; color: "#22344a" } }
                        MenuItem { text: "Console / Info"; onTriggered: consoleDialog.open() }
                        MenuItem { text: "About"; onTriggered: aboutDialog.open() }
                        MenuSeparator { contentItem: Rectangle { implicitHeight: 1; color: "#22344a" } }
                        MenuItem { text: "Close wallet"; onTriggered: Qt.quit() }
                    }
                }

                Item { height: 8 }

                Repeater {
                    model: [
                        {label: "Overview", idx: 1},
                        {label: "Send", idx: 2},
                        {label: "Receive", idx: 3},
                        {label: "Transactions", idx: 4},
                        {label: "Wallet", idx: 5},
                        {label: "Network", idx: 6}
                    ]
                    delegate: Rectangle {
                        Layout.fillWidth: true
                        height: 44
                        radius: 10
                        color: currentPage === modelData.idx ? "#13283a" : "transparent"
                        border.color: currentPage === modelData.idx ? "#1f5670" : "transparent"
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: 14
                            text: modelData.label
                            color: currentPage === modelData.idx ? accent2 : muted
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
                        Text { visible: !wallet.spvMode; anchors.horizontalCenter: parent.horizontalCenter; text: wallet.staking ? "Staking active" : (wallet.locked ? "Wallet locked" : "Staking off"); color: wallet.staking ? good : warn; font.pixelSize: 13; font.bold: true }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: (client.connections || 0) + " connections"; color: muted; font.pixelSize: 12 }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: (client.blocks || 0) > 0 ? "Block " + client.blocks : "Syncing..."; color: muted; font.pixelSize: 11 }
                    }
                }
            }
        }

        // Main content
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            Image {
                anchors.centerIn: parent
                width: Math.min(parent.width, parent.height) * 0.55
                height: width
                source: "qrc:/qml/unify.png"
                fillMode: Image.PreserveAspectFit
                opacity: 0.07
                smooth: true
            }

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // Compact nav (mobile)
            Rectangle {
                visible: compact
                Layout.fillWidth: true
                Layout.preferredHeight: 52
                color: "#0e1722"
                border.color: line
                Flickable {
                    anchors.fill: parent
                    anchors.leftMargin: 6
                    anchors.rightMargin: 6
                    anchors.topMargin: 6
                    anchors.bottomMargin: 6
                    contentWidth: navRow.implicitWidth
                    contentHeight: height
                    clip: true
                    flickableDirection: Flickable.HorizontalFlick
                    boundsBehavior: Flickable.StopAtBounds
                    Row {
                        id: navRow
                        spacing: 6
                        height: parent.height
                        Image {
                            source: "qrc:/qml/unify.png"
                            width: 28
                            height: 28
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Item { width: 2; height: 1 }
                        Repeater {
                            model: [
                                {label: "Overview", idx: 1},
                                {label: "Send", idx: 2},
                                {label: "Receive", idx: 3},
                                {label: "Transactions", idx: 4},
                                {label: "Wallet", idx: 5},
                                {label: "Network", idx: 6}
                            ]
                            delegate: Rectangle {
                                height: parent.height
                                width: Math.max(modelData.label === "Send" ? 80 : 92, navText.implicitWidth + (modelData.label === "Send" ? 12 : 18))
                                radius: 10
                                color: currentPage === modelData.idx ? "#13283a" : "transparent"
                                border.color: currentPage === modelData.idx ? "#1f5670" : "transparent"
                                Text { id: navText; anchors.centerIn: parent; text: modelData.label; color: currentPage === modelData.idx ? accent2 : muted; font.pixelSize: 17; font.weight: currentPage === modelData.idx ? Font.DemiBold : Font.Medium }
                                MouseArea { anchors.fill: parent; onClicked: currentPage = modelData.idx }
                            }
                        }
                    }
                }
            }

            // Top bar
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: compact ? 56 : 72
                color: "#0e1722"
                border.color: line
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: compact ? 12 : 28
                    anchors.rightMargin: compact ? 12 : 28
                    Text { text: ["Debug","Overview","Send","Receive","Transactions","Wallet","Network"][currentPage]; color: textColor; font.pixelSize: compact ? 20 : 24; font.bold: true }
                    Item { Layout.fillWidth: true }
                    Rectangle {
                        radius: 999; color: "#2a1a10"; border.color: "#a86a2a"; height: 34; width: spvLbl.implicitWidth + 24
                        Text { id: spvLbl; anchors.centerIn: parent; text: "SPV Lite"; color: "#ffcf8a"; font.pixelSize: 12; font.weight: Font.DemiBold }
                    }
                    Rectangle {
                        radius: 999; color: "#102030"; border.color: "#1f5670"; height: 34; width: statusRow.implicitWidth + 24
                        Row { id: statusRow; anchors.centerIn: parent; spacing: 8
                            Rectangle { width: 8; height: 8; radius: 4; color: (client.connections||0) > 0 ? good : warn; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: (client.connections||0) > 0 ? "Connected" : "No peers"; color: muted; font.pixelSize: 12 }
                        }
                    }
                    Rectangle {
                        visible: !compact
                        radius: 999; color: "#102030"; border.color: line; height: 34; width: blk.implicitWidth + 24
                        Text { id: blk; anchors.centerIn: parent; text: "Block " + (client.blocks || 0); color: muted; font.pixelSize: 12 }
                    }

                }
            }

            // Status banner
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: wallet.statusMessage && wallet.statusMessage.length > 0 ? 38 : 0
                visible: wallet.statusMessage && wallet.statusMessage.length > 0
                color: "#102030"
                border.color: "#1f5670"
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
                Layout.margins: compact ? 10 : 28
                currentIndex: currentPage

                // Debug
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: compact ? 14 : 28
                        spacing: 14
                        Text { text: "Debug"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        Text { text: "Copy this when reporting sync/wallet issues."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 220
                            radius: 10
                            color: "#101a24"
                            border.color: "#22344a"
                            TextEdit {
                                id: debugCopyText
                                anchors.fill: parent
                                anchors.margins: 10
                                readOnly: true
                                selectByMouse: true
                                wrapMode: TextEdit.Wrap
                                color: "#8fd3ee"
                                font.pixelSize: 15
                                text: spvDbg.text
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            Button {
                                Layout.fillWidth: compact
                                text: "Copy debug info"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { debugCopyText.selectAll(); debugCopyText.copy(); debugCopyText.deselect(); }
                            }
                            Button {
                                Layout.fillWidth: compact
                                text: "Rescan SPV"
                                padding: 10
                                background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                                contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: debugRescanText2.text = wallet.requestSPVRescan()
                            }
                        }
                        Button {
                            Layout.fillWidth: true
                            text: "Import SPV bootstrap (from Download)"
                            padding: 10
                            background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                            contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                            onClicked: {
                                var msg = wallet.importBootstrap();
                                debugRescanText2.text = msg;
                                if (msg.indexOf("Imported bootstrap") === 0) quitTimer.start();
                            }
                        }
                        Timer { id: quitTimer; interval: 1500; repeat: false; onTriggered: Qt.quit() }
                        Text { id: debugRescanText2; text: ""; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        Item { Layout.fillHeight: true }
                    }
                }

                // Overview
                ColumnLayout {
                    spacing: compact ? 12 : 20
                    Rectangle {
                        visible: wallet.spvMode && !wallet.hasCheckpoint && (client.blocks < 10000)
                        Layout.fillWidth: true
                        radius: 12
                        color: "#162433"
                        border.color: "#2a5f7a"
                        implicitHeight: bootCol.implicitHeight + 24
                        ColumnLayout {
                            id: bootCol
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 8
                            Text { text: "Fast start: import SPV bootstrap"; color: "#d7effb"; font.pixelSize: 14; font.bold: true }
                            Text { text: "Put unify-spv-bootstrap.tar.gz (or spvheaders.dat) in Download, then import. The app will close and apply on reopen."; color: muted; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            Button {
                                Layout.alignment: Qt.AlignLeft
                                text: "Import SPV bootstrap"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { var msg = wallet.importBootstrap(); bootStatus.text = msg; if (msg.indexOf("Imported bootstrap") === 0) bootQuit.start(); }
                            }
                            Text { id: bootStatus; text: ""; color: muted; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        }
                        Timer { id: bootQuit; interval: 1500; repeat: false; onTriggered: Qt.quit() }
                    }
                    GridLayout {
                        Layout.fillWidth: true
                        columns: compact ? 1 : 3
                        columnSpacing: 18
                        rowSpacing: compact ? 10 : 18
                        Repeater {
                            model: [
                                {name: "Available balance", value: fmt2(wallet.balance), unit: "UNIFY", color: textColor},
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
                                    Text { text: modelData.name; color: "#7fcfe8"; font.pixelSize: 13 }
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
                            anchors.margins: compact ? 12 : 22
                            spacing: 12
                            Text { text: "Recent transactions"; color: "#1fb6e6"; font.pixelSize: 18; font.bold: true }
                            Rectangle { Layout.fillWidth: true; height: 1; color: line }
                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                model: recentTransactions
                                spacing: 0
                                delegate: Item {
                                    width: ListView.view.width
                                    height: 62
                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.bottomMargin: 6
                                        radius: 10
                                        color: panel2
                                        RowLayout {
                                            anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
                                            Column {
                                                Layout.fillWidth: true
                                                spacing: 3
                                                Text { text: (model.label && String(model.label).length > 0) ? model.label : (model.address || "Transaction"); color: textColor; font.pixelSize: 13; elide: Text.ElideRight; width: parent.width }
                                                Text { text: model.date ? Qt.formatDateTime(model.date, "yyyy-MM-dd hh:mm") : ""; color: muted; font.pixelSize: 11 }
                                            }
                                            Text { text: model.formattedAmount || ""; color: (String(model.formattedAmount||"").indexOf("-") >= 0) ? danger : good; font.pixelSize: 13; font.bold: true }
                                        }
                                    }
                                }
                                Text {
                                    anchors.centerIn: parent
                                    visible: !parent.model || (parent.count !== undefined && parent.count === 0)
                                    text: "No transactions yet"
                                    color: "#93a7bf"; font.pixelSize: 14
                                }
                            }
                        }
                    }
                }

                // Send
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: compact ? 14 : 28; spacing: 16
                        Text { text: "Send UNIFY"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Text { text: "Send coins to a Unify address."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }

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
                                color: "#8fd3ee"
                                selectionColor: "#1fb6e6"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#101a24"; border.color: sendAddress.activeFocus ? "#1fb6e6" : "#22344a" }
                                padding: 10
                                selectByMouse: true
                            }

                            Text { text: "Label"; color: muted; font.pixelSize: 13 }
                            TextField {
                                id: sendLabel
                                Layout.fillWidth: true
                                placeholderText: "Optional label"
                                placeholderTextColor: "#6f7f92"
                                color: "#8fd3ee"
                                selectionColor: "#1fb6e6"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#101a24"; border.color: sendLabel.activeFocus ? "#1fb6e6" : "#22344a" }
                                padding: 10
                                selectByMouse: true
                            }

                            Text { text: "Amount"; color: muted; font.pixelSize: 13 }
                            TextField {
                                id: sendAmount
                                Layout.fillWidth: true
                                Layout.preferredWidth: compact ? -1 : 260
                                placeholderText: "0.00"
                                placeholderTextColor: "#6f7f92"
                                color: "#8fd3ee"
                                selectionColor: "#1fb6e6"
                                selectedTextColor: "#08111b"
                                background: Rectangle { radius: 8; color: "#101a24"; border.color: sendAmount.activeFocus ? "#1fb6e6" : "#22344a" }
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
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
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
                                contentItem: Text { text: parent.text; color: textColor; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { sendAddress.text = ""; sendAmount.text = ""; sendLabel.text = "" }
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }

                // Receive
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: compact ? 14 : 28; spacing: 16
                        Text { text: "Receive UNIFY"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Text { text: "Share a receiving address. Generate a new one for each payment if you want better privacy."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: compact ? 140 : 72
                            radius: 12
                            color: "#101a24"
                            border.color: line
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 14; spacing: 10
                                ColumnLayout { Layout.fillWidth: true; spacing: 4
                                    Text { text: "Current receive address"; color: muted; font.pixelSize: 11 }
                                    Text { text: wallet.receiveAddress || "No address yet — generate one"; color: textColor; font.pixelSize: 13; font.family: "monospace"; elide: Text.ElideMiddle; wrapMode: Text.NoWrap; Layout.fillWidth: true }
                                }
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 10
                                    Button {
                                        Layout.fillWidth: compact
                                        text: "Copy"
                                        padding: 10
                                        background: Rectangle { radius: 8; color: parent.down ? "#263141" : "#1b2430"; border.color: line }
                                        contentItem: Text { text: parent.text; color: textColor; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                        onClicked: wallet.copyReceiveAddress()
                                    }
                                    Button {
                                        Layout.fillWidth: compact
                                        text: "New address"
                                        padding: 10
                                        background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                        contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                        onClicked: wallet.newAddress("Receive")
                                    }
                                    Item { visible: !compact; Layout.fillWidth: true }
                                }
                            }
                        }

                        Text { text: "Your addresses"; color: muted; font.pixelSize: 13 }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 10
                            color: "#101a24"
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
                                        Text { text: model.address || ""; color: textColor; font.pixelSize: 12; font.family: "monospace"; Layout.fillWidth: true; elide: Text.ElideMiddle }
                                    }
                                    MouseArea { anchors.fill: parent; onClicked: { wallet.selectReceiveAddress(model.address || "") } }
                                }
                                Text { anchors.centerIn: parent; visible: !parent.model || parent.count === 0; text: "No receive addresses found"; color: muted; font.pixelSize: 13 }
                            }
                        }
                    }
                }

                // Transactions
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: compact ? 12 : 22; spacing: 12
                        Text { text: "Transactions"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            model: transactions
                            spacing: 0
                            delegate: Item {
                                width: ListView.view.width
                                height: 66
                                Rectangle {
                                    anchors.fill: parent
                                    anchors.bottomMargin: 6
                                    radius: 10
                                    color: panel2
                                    RowLayout {
                                        anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
                                        Column { Layout.fillWidth: true; spacing: 3
                                            Text { text: (model.label && String(model.label).length > 0) ? model.label : (model.address || "Transaction"); color: textColor; font.pixelSize: 13; elide: Text.ElideRight; width: parent.width }
                                            Text { text: (model.date ? Qt.formatDateTime(model.date, "yyyy-MM-dd hh:mm") : "") + (model.address ? "  •  " + model.address : ""); color: muted; font.pixelSize: 11; elide: Text.ElideMiddle; width: parent.width }
                                        }
                                        Text { text: model.formattedAmount || ""; color: (String(model.formattedAmount||"").indexOf("-") >= 0) ? danger : good; font.pixelSize: 14; font.bold: true }
                                    }
                                }
                            }
                            Text { anchors.centerIn: parent; visible: !parent.model || (parent.count !== undefined && parent.count === 0); text: "No transactions yet"; color: muted; font.pixelSize: 14 }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            Button {
                                text: "Previous"
                                enabled: wallet.txPage > 0
                                opacity: enabled ? 1.0 : 0.45
                                padding: 8
                                background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#22344a" }
                                contentItem: Text { text: parent.text; color: parent.enabled ? "#d7effb" : "#66788c"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: wallet.prevTxPage()
                            }
                            Text { text: (wallet.txPage + 1) + "/" + Math.max(1, Math.ceil(wallet.txTotal / 20)); color: muted; font.pixelSize: 12; font.bold: true }
                            Button {
                                text: "Next"
                                enabled: ((wallet.txPage + 1) * 20) < wallet.txTotal
                                opacity: enabled ? 1.0 : 0.45
                                padding: 8
                                background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#22344a" }
                                contentItem: Text { text: parent.text; color: parent.enabled ? "#d7effb" : "#66788c"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: wallet.nextTxPage()
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }
                }


                // Wallet
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: compact ? 14 : 28
                        spacing: 14
                        Text { text: "Wallet"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        Text { text: "Backup or import your wallet file."; color: muted; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        Button {
                            Layout.fillWidth: compact
                            text: "Backup wallet"
                            padding: 10
                            background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#1f5670" }
                            contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                            onClicked: backupDialog.open()
                        }
                        Button {
                            Layout.fillWidth: compact
                            text: "Import wallet"
                            padding: 10
                            background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#5a3a1f" }
                            contentItem: Text { text: parent.text; color: "#f2c18a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                            onClicked: importDialog.open()
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
                // Network
                Rectangle {
                    radius: 16; color: "#CC121b26"; border.color: line
                    Flickable {
                        anchors.fill: parent
                        contentWidth: width
                        contentHeight: netCol.implicitHeight + (compact ? 28 : 56)
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    ColumnLayout {
                        id: netCol
                        width: parent.width - (compact ? 28 : 56)
                        x: compact ? 14 : 28
                        y: compact ? 14 : 28
                        spacing: 14
                        Text { text: "Network"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        GridLayout {
                            columns: 2; columnSpacing: 24; rowSpacing: 12
                            Text { text: "Connections"; color: muted; font.pixelSize: 14 }
                            Text { text: String(client.connections || 0); color: textColor; font.pixelSize: 14; font.bold: true }
                            Text { text: "Blocks"; color: muted; font.pixelSize: 14 }
                            Text { id: blocksText; text: String(client.blocks || 0); color: textColor; font.pixelSize: 14; font.bold: true }
                            Text { text: "Version"; color: muted; font.pixelSize: 14 }
                            Text { text: client.version || ""; color: textColor; font.pixelSize: 14; font.bold: true }
                            Text { text: "Staking"; color: muted; font.pixelSize: 14 }
                            Text { text: wallet.staking ? "Active" : (wallet.locked ? "Locked" : "Inactive"); color: wallet.staking ? good : warn; font.pixelSize: 14; font.bold: true }
                            Text { text: "Balance"; color: muted; font.pixelSize: 14 }
                            Text { text: fmt2(wallet.balance) + " UNIFY"; color: textColor; font.pixelSize: 14; font.bold: true }
                        }

                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        Text { text: "SPV bootstrap"; color: "#1fb6e6"; font.pixelSize: 16; font.bold: true }
                        Text { text: "Download the bootstrap, extract into Download, then import. The app will close to apply it."; color: muted; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            Button {
                                Layout.fillWidth: true
                                text: "Download bootstrap"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: Qt.openUrlExternally("https://github.com/zastils/unify-wallet/releases/download/v1.3.0.5-android-spv.1/unify-spv-bootstrap.tar.gz")
                            }
                            Button {
                                Layout.fillWidth: true
                                text: "Import bootstrap"
                                padding: 10
                                background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                                contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { var msg = wallet.importBootstrap(); netBootStatus.text = msg; if (msg.indexOf("Imported bootstrap") === 0) netBootQuit.start(); }
                            }
                        }
                        Timer { id: netBootQuit; interval: 1500; repeat: false; onTriggered: Qt.quit() }
                        Text { id: netBootStatus; text: ""; color: muted; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        Rectangle { Layout.fillWidth: true; height: 1; color: line }
                        Text { visible: false; text: "Wallet lock"; color: "#1fb6e6"; font.pixelSize: 16; font.bold: true }
                        TextField {
                            id: passField
                            visible: wallet.locked
                            Layout.fillWidth: true
                            Layout.preferredWidth: compact ? -1 : 360
                            Layout.maximumWidth: compact ? -1 : 420
                            placeholderText: "Passphrase"
                            placeholderTextColor: "#6f7f92"
                            echoMode: TextInput.Password
                            color: "#eaf4ff"
                            selectionColor: "#1fb6e6"
                            selectedTextColor: "#06131a"
                            background: Rectangle { radius: 8; color: "#101a24"; border.color: passField.activeFocus ? "#1fb6e6" : "#22344a" }
                            padding: 10
                            selectByMouse: true
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: compact ? 1 : 3
                            columnSpacing: 10
                            rowSpacing: 10
                            Button {
                                visible: wallet.locked
                                Layout.fillWidth: compact
                                text: "Unlock"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { wallet.unlock(passField.text, false); passField.text = "" }
                            }
                            Button {
                                visible: false
                                Layout.fillWidth: compact
                                text: "Unlock for staking only"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#1f5670" }
                                contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: { wallet.unlock(passField.text, true); passField.text = "" }
                            }
                            Button {
                                visible: false
                                Layout.fillWidth: compact
                                text: "Lock wallet"
                                padding: 10
                                background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                                contentItem: Text { text: parent.text; color: "#d7effb"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: wallet.lock()
                            }
                        }

                        Text { visible: false; text: "Manual node"; color: muted; font.pixelSize: 13 }
                        TextField {
                            id: nodeField
                            visible: false
                            Layout.fillWidth: true
                            text: "62.83.182.165:18649"
                            placeholderText: "IP:port"
                            placeholderTextColor: "#6f7f92"
                            color: "#eaf4ff"
                            selectionColor: "#1fb6e6"
                            selectedTextColor: "#06131a"
                            background: Rectangle { radius: 8; color: "#101a24"; border.color: nodeField.activeFocus ? "#1fb6e6" : "#22344a" }
                            padding: 10
                            selectByMouse: true
                        }
                        RowLayout {
                            visible: false
                            Layout.fillWidth: true
                            spacing: 10
                            Button {
                                Layout.fillWidth: compact
                                text: "Add/connect node"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                                onClicked: spvRescanResult.text = wallet.addNode(nodeField.text)
                            }
                            Button {
                                visible: wallet.spvMode
                                Layout.fillWidth: compact
                                text: "SPV rescan"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#1f5670" }
                                contentItem: Text { text: parent.text; color: "#d7effb"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap }
                                onClicked: spvRescanResult.text = wallet.requestSPVRescan()
                            }
                        }
                        Text { id: spvRescanResult; visible: false; color: muted; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        TextEdit { id: spvDbg; visible: false; color: "#8fd3ee"; font.pixelSize: 11; wrapMode: TextEdit.Wrap; Layout.fillWidth: true; readOnly: true; selectByMouse: true; selectionColor: "#2c7ea2" }

                        Rectangle { visible: false; Layout.fillWidth: true; height: 1; color: "#22344a"; Layout.topMargin: 8; Layout.bottomMargin: 8 }
                        Text { visible: false; text: "Import wallet.dat (copy from phone storage)"; color: fg; font.pixelSize: 14; font.bold: true }
                        TextField {
                            id: importPathField
                            visible: false
                            Layout.fillWidth: true
                            placeholderText: "/sdcard/Download/wallet.dat"
                            text: "/sdcard/Download/wallet.dat"
                            color: fg
                            placeholderTextColor: "#6e8aa3"
                            background: Rectangle { radius: 8; color: "#101a24"; border.color: importPathField.activeFocus ? "#1fb6e6" : "#22344a" }
                            padding: 10
                            selectByMouse: true
                        }
                        RowLayout {
                            visible: false
                            Layout.fillWidth: true
                            spacing: 10
                            Button {
                                Layout.fillWidth: compact
                                text: "Import wallet.dat"
                                padding: 10
                                background: Rectangle { radius: 8; color: parent.down ? "#203044" : "#182333"; border.color: "#5a3a1f" }
                                contentItem: Text { text: parent.text; color: "#f2c18a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap }
                                onClicked: spvRescanResult.text = wallet.importWalletFile(importPathField.text)
                            }
                        }
                        // No UI-thread polling/timers (caused freezes). Header load is triggered in C++ on wallet init.
                        Item { Layout.fillHeight: true }
                    }
                    }
                }
            }
        }
        }
    }

    Rectangle {
        id: loadingOverlay
        anchors.fill: parent
        color: "#0b1118"
        visible: true
        opacity: 1.0
        z: 999
        Behavior on opacity { NumberAnimation { duration: 350 } }
        function done() { loadingOverlay.opacity = 0.0; hideTimer.restart() }
        Column {
            anchors.centerIn: parent
            spacing: 14
            width: Math.min(parent.width - 60, 320)
            Image { source: "../bitcoin.png"; width: 72; height: 72; fillMode: Image.PreserveAspectFit; anchors.horizontalCenter: parent.horizontalCenter; smooth: true }
            Text { text: "Unify Wallet"; color: "#8fd3ee"; font.pixelSize: 24; font.bold: true; anchors.horizontalCenter: parent.horizontalCenter }
            Text { text: "SPV Lite"; color: "#f2c18a"; font.pixelSize: 12; anchors.horizontalCenter: parent.horizontalCenter }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                color: "#93a7bf"; font.pixelSize: 14
                text: {
                    var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                    if (s.indexOf("loading") === 0) return "Loading blockchain...";
                    if (s.indexOf("loaded") === 0) return "Starting...";
                    return "Loading wallet...";
                }
            }
            Rectangle {
                visible: {
                    var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                    return s.indexOf("loading") === 0;
                }
                width: parent.width; height: 8; radius: 4; color: "#16212c"
                anchors.horizontalCenter: parent.horizontalCenter
                Rectangle {
                    height: parent.height; radius: 4; color: "#1fb6e6"
                    width: {
                        var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                        var target = 0;
                        if (s.indexOf("loading") === 0) { var parts = s.split(" "); if (parts.length > 1) target = parseInt(parts[1]) || 0; }
                        var cur = client.blocks || 0;
                        if (target <= 0) return 0;
                        return parent.width * Math.min(1, cur / target);
                    }
                }
            }
            Text {
                visible: {
                    var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                    return s.indexOf("loading") === 0;
                }
                anchors.horizontalCenter: parent.horizontalCenter
                color: "#66788c"; font.pixelSize: 12
                text: {
                    var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                    var target = 0;
                    if (s.indexOf("loading") === 0) { var parts = s.split(" "); if (parts.length > 1) target = parseInt(parts[1]) || 0; }
                    var cur = client.blocks || 0;
                    return cur + (target > 0 ? " / " + target + " blocks" : " blocks");
                }
            }
        }
        Timer { id: hideTimer; interval: 400; running: false; repeat: false; onTriggered: loadingOverlay.visible = false }
        Timer {
            interval: 500; running: loadingOverlay.visible; repeat: true
            onTriggered: {
                var s = (wallet && wallet.spvLoadStatus) ? wallet.spvLoadStatus : "";
                if (s.indexOf("loaded") === 0 || s === "no file") { loadingOverlay.done(); return; }
                if (s.indexOf("loading") === 0) {
                    var parts = s.split(" ");
                    var target = (parts.length > 1) ? (parseInt(parts[1]) || 0) : 0;
                    var cur = client.blocks || 0;
                    if (target > 0 && cur >= target) loadingOverlay.done();
                }
            }
        }
        MouseArea { anchors.fill: parent; onClicked: loadingOverlay.done() }
    }

    Dialog {
        id: aboutDialog
        title: "About Unify Wallet"
        header: Label {
            text: aboutDialog.title
            color: "#8fd3ee"
            font.pixelSize: 16
            font.bold: true
            padding: 16
            background: Rectangle { color: "#121b26"; radius: 12 }
        }
        palette.window: "#171d26"
        palette.windowText: "#e8eef6"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: Math.min(window.width - 24, 460)
        background: Rectangle { color: "#121b26"; border.color: "#22344a"; radius: 12 }
        footer: DialogButtonBox {
            background: Rectangle { color: "#121b26"; radius: 12 }
            Button {
                text: "Close"
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
                contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
            }
        }
        contentItem: Column {
            spacing: 10
            padding: 8
            Text { text: "Unify Wallet"; color: "#1fb6e6"; font.pixelSize: 22; font.bold: true }
            Text { text: wallet && wallet.aboutText ? "" : "" ; visible: false }
            Text {
                width: Math.min(window.width - 80, 400)
                wrapMode: Text.WordWrap
                color: "#8fd3ee"
                font.pixelSize: 13
                text: "Modern Qt/QML interface for the Unify network.\n\nVersion: " + (client.version || "unknown") + "\n\nBack up your wallet regularly and keep the backup offline."
            }
        }
    }

    Dialog {
        id: consoleDialog
        title: "Console / Info"
        header: Label {
            text: consoleDialog.title
            color: "#d7effb"
            font.pixelSize: 16
            font.bold: true
            padding: 16
            background: Rectangle { color: "#121b26"; radius: 12 }
        }
        palette.window: "#121b26"
        palette.windowText: "#d7effb"
        palette.text: "#d7effb"
        palette.button: "#182333"
        palette.buttonText: "#d7effb"
        palette.base: "#101a24"
        modal: true
        anchors.centerIn: parent
        width: Math.min(window.width - 24, 720)
        height: Math.min(window.height - 24, 560)
        background: Rectangle { color: "#121b26"; border.color: "#22344a"; radius: 12 }
        footer: DialogButtonBox {
            background: Rectangle { color: "#121b26"; radius: 12 }
            Button {
                text: "Close"
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
                contentItem: Text { text: parent.text; color: "#d7effb"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
            }
        }
        contentItem: ColumnLayout {
            spacing: 10
            Text { text: "Wallet / network info"; color: "#1fb6e6"; font.pixelSize: 16; font.bold: true }
            GridLayout {
                columns: 4
                columnSpacing: 14
                rowSpacing: 4
                Text { text: "Connections:"; color: "#93a7bf"; font.pixelSize: 12 }
                Text { text: String(client.connections || 0); color: "#d7effb"; font.pixelSize: 12 }
                Text { text: "Blocks:"; color: "#93a7bf"; font.pixelSize: 12 }
                Text { text: String(client.blocks || 0); color: "#d7effb"; font.pixelSize: 12 }
                Text { text: "Version:"; color: "#93a7bf"; font.pixelSize: 12 }
                Text { text: client.version || ""; color: "#d7effb"; font.pixelSize: 12 }
                Text { text: "Staking:"; color: "#93a7bf"; font.pixelSize: 12 }
                Text { text: wallet.staking ? "active" : (wallet.locked ? "locked" : "inactive"); color: "#d7effb"; font.pixelSize: 12 }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Button {
                    text: "Rescan SPV"
                    padding: 8
                    background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                    contentItem: Text { text: parent.text; color: "#d7effb"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: debugRescanText.text = wallet.requestSPVRescan()
                }
                Text { id: debugRescanText; text: ""; color: "#93a7bf"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: "#22344a" }
            Text { text: "RPC console"; color: "#1fb6e6"; font.pixelSize: 14; font.bold: true }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: "#0c141d"
                border.color: "#22344a"
                radius: 8
                ScrollView {
                    id: consoleScroll
                    anchors.fill: parent
                    anchors.margins: 8
                    clip: true
                    TextArea {
                        id: consoleOutput
                        readOnly: true
                        wrapMode: TextEdit.WrapAnywhere
                        selectByMouse: true
                        color: "#bfe6f7"
                        selectionColor: "#1fb6e6"
                        selectedTextColor: "#06131a"
                        font.family: "monospace"
                        font.pixelSize: 12
                        background: null
                        text: "Welcome to the Unify RPC console.\nType 'help' for a list of commands.\n"
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                TextField {
                    id: rpcInput
                    Layout.fillWidth: true
                    placeholderText: "Enter RPC command (e.g. getinfo, getstakinginfo, getwalletinfo)"
                    placeholderTextColor: "#6f7f92"
                    color: "#eaf4ff"
                    selectionColor: "#1fb6e6"
                    selectedTextColor: "#06131a"
                    background: Rectangle { radius: 8; color: "#101a24"; border.color: rpcInput.activeFocus ? "#1fb6e6" : "#22344a" }
                    padding: 10
                    selectByMouse: true
                    font.family: "monospace"
                    onAccepted: {
                        var cmd = rpcInput.text.trim()
                        if (cmd.length === 0) return
                        var result = wallet.executeRpc(cmd)
                        consoleOutput.text += "\n> " + cmd + "\n" + (result && result.length > 0 ? result : "(no result)") + "\n"
                        rpcInput.text = ""
                        consoleOutput.cursorPosition = consoleOutput.length
                        consoleScroll.ScrollBar.vertical.position = 1.0 - consoleScroll.ScrollBar.vertical.size
                    }
                }
                Button {
                    text: "Run"
                    padding: 10
                    background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                    contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: rpcInput.accepted()
                }
            }
        }
    }

    Dialog {
        id: backupDialog
        title: "Backup wallet"
        header: Label {
            text: backupDialog.title
            color: "#8fd3ee"
            font.pixelSize: 16
            font.bold: true
            padding: 16
            background: Rectangle { color: "#121b26"; radius: 12 }
        }
        palette.window: "#171d26"
        palette.windowText: "#e8eef6"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: 520
        background: Rectangle { color: "#121b26"; border.color: "#22344a"; radius: 12 }
        contentItem: ColumnLayout {
            spacing: 12
            width: 480
            Text { text: "Save a backup copy of wallet.dat"; color: "#8fd3ee"; font.pixelSize: 14; font.bold: true }
            Text { text: "Save a backup copy of wallet.dat to your phone storage."; color: "#93a7bf"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            TextField {
                id: backupPath
                Layout.fillWidth: true
                text: "/storage/emulated/0/Download/unify-wallet-backup.dat"
                placeholderText: "/storage/emulated/0/Download/unify-wallet-backup.dat"
                placeholderTextColor: "#6f7f92"
                color: "#8fd3ee"
                selectionColor: "#1fb6e6"
                selectedTextColor: "#08111b"
                background: Rectangle { radius: 8; color: "#101a24"; border.color: backupPath.activeFocus ? "#1fb6e6" : "#22344a" }
                padding: 10
                selectByMouse: true
            }
            RowLayout {
                spacing: 10
                Button {
                    text: "Save backup"
                    padding: 10
                    background: Rectangle { radius: 8; color: parent.down ? "#1796bf" : "#1fb6e6" }
                    contentItem: Text { text: parent.text; color: "#06131a"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: { wallet.backupWallet(backupPath.text); backupDialog.close() }
                }
                Button {
                    text: "Cancel"
                    padding: 10
                    background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                    contentItem: Text { text: parent.text; color: "#8fd3ee"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: backupDialog.close()
                }
            }
        }
    }

    Dialog {
        id: importDialog
        title: "Import wallet"
        palette.window: "#121b26"
        palette.text: "#e8eef6"
        palette.button: "#1b2430"
        palette.buttonText: "#e8eef6"
        palette.base: "#111821"
        modal: true
        anchors.centerIn: parent
        width: 520
        background: Rectangle { color: "#121b26"; border.color: "#22344a"; radius: 12 }
        contentItem: ColumnLayout {
            spacing: 12
            width: 480
            Text { text: "Import wallet.dat from phone storage"; color: "#8fd3ee"; font.pixelSize: 14; font.bold: true }
            Text { text: "Copy your wallet.dat to Downloads first. After import, close and reopen the app."; color: "#93a7bf"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            TextField {
                id: importPath
                Layout.fillWidth: true
                text: "/storage/emulated/0/Download/wallet.dat"
                placeholderText: "/storage/emulated/0/Download/wallet.dat"
                placeholderTextColor: "#6f7f92"
                color: "#8fd3ee"
                selectionColor: "#1fb6e6"
                selectedTextColor: "#08111b"
                background: Rectangle { radius: 8; color: "#101a24"; border.color: importPath.activeFocus ? "#1fb6e6" : "#22344a" }
                padding: 10
                selectByMouse: true
            }
            RowLayout {
                spacing: 10
                Button {
                    text: "Import"
                    padding: 10
                    background: Rectangle { radius: 8; color: parent.down ? "#a85a2a" : "#c96a2f" }
                    contentItem: Text { text: parent.text; color: "#fff5ec"; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: { wallet.importWalletFile(importPath.text); importDialog.close() }
                }
                Button {
                    text: "Cancel"
                    padding: 10
                    background: Rectangle { radius: 8; color: "#182333"; border.color: "#22344a" }
                    contentItem: Text { text: parent.text; color: "#8fd3ee"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    onClicked: importDialog.close()
                }
            }
        }
    }
}
