#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QObject>
#include <QString>
#include <QVariantList>

class MockWallet : public QObject {
    Q_OBJECT
    Q_PROPERTY(double balance READ balance CONSTANT)
    Q_PROPERTY(double stake READ stake CONSTANT)
    Q_PROPERTY(double unconfirmed READ unconfirmed CONSTANT)
    Q_PROPERTY(bool staking READ staking CONSTANT)
    Q_PROPERTY(bool locked READ locked CONSTANT)
    Q_PROPERTY(QString receiveAddress READ receiveAddress CONSTANT)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusMessageChanged)
public:
    double balance() const { return 27373.49; }
    double stake() const { return 27373.49; }
    double unconfirmed() const { return 0.0; }
    bool staking() const { return true; }
    bool locked() const { return false; }
    QString receiveAddress() const { return QStringLiteral("UeQ7vKp9mN2xR4tY6wB8cD1fG3hJ5kL7mN"); }
    QString statusMessage() const { return m_status; }
    Q_INVOKABLE QString newAddress(const QString &) { m_status = "New receive address created (preview)."; emit statusMessageChanged(); return receiveAddress(); }
    Q_INVOKABLE QString sendToAddress(const QString &, const QString &, const QString &) { m_status = "Send is disabled in preview."; emit statusMessageChanged(); return m_status; }
    Q_INVOKABLE bool unlock(const QString &, bool) { m_status = "Unlock is disabled in preview."; emit statusMessageChanged(); return false; }
    Q_INVOKABLE void lock() { m_status = "Lock is disabled in preview."; emit statusMessageChanged(); }
    Q_INVOKABLE QString copyReceiveAddress() { m_status = "Address copied (preview)."; emit statusMessageChanged(); return receiveAddress(); }
    Q_INVOKABLE QString backupWallet(const QString &) { m_status = "Backup is disabled in preview."; emit statusMessageChanged(); return m_status; }
    Q_INVOKABLE QString aboutText() const { return QStringLiteral("Unify Wallet preview"); }
    Q_INVOKABLE QString executeRpc(const QString &command) {
        if (command == "getinfo") return QStringLiteral("{\n  \"version\": 1030005,\n  \"balance\": 27373.49,\n  \"blocks\": 1164600,\n  \"connections\": 8\n}");
        if (command == "help") return QStringLiteral("getinfo\ngetstakinginfo\ngetwalletinfo\ngetblockcount\nhelp");
        return QStringLiteral("RPC not available in preview (command: ") + command + ")";
    }
signals:
    void statusMessageChanged();
private:
    QString m_status;
};

class MockClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(int connections READ connections CONSTANT)
    Q_PROPERTY(int blocks READ blocks CONSTANT)
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(bool syncing READ syncing CONSTANT)
public:
    int connections() const { return 8; }
    int blocks() const { return 1164600; }
    QString version() const { return QStringLiteral("v1.3.0.5-g-POS"); }
    bool syncing() const { return false; }
};

#include "qml_preview.moc"

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    MockWallet wallet;
    MockClient client;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("wallet", &wallet);
    engine.rootContext()->setContextProperty("client", &client);
    engine.rootContext()->setContextProperty("transactions", QVariantList());
    engine.rootContext()->setContextProperty("addresses", QVariantList());
    engine.load(QUrl(QStringLiteral("qrc:/qml/Main.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    return app.exec();
}
