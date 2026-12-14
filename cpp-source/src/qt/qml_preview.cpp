#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QObject>
#include <QString>

class MockWallet : public QObject {
    Q_OBJECT
    Q_PROPERTY(double balance READ balance CONSTANT)
    Q_PROPERTY(double stake READ stake CONSTANT)
    Q_PROPERTY(double unconfirmed READ unconfirmed CONSTANT)
    Q_PROPERTY(bool staking READ staking CONSTANT)
public:
    double balance() const { return 27373.49; }
    double stake() const { return 27373.49; }
    double unconfirmed() const { return 0.0; }
    bool staking() const { return true; }
};

class MockClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(int connections READ connections CONSTANT)
    Q_PROPERTY(int blocks READ blocks CONSTANT)
    Q_PROPERTY(QString version READ version CONSTANT)
public:
    int connections() const { return 3; }
    int blocks() const { return 1164600; }
    QString version() const { return QStringLiteral("v1.3.0.5-g-POS"); }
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
    engine.load(QUrl(QStringLiteral("qrc:/qml/Main.qml")));
    if (engine.rootObjects().isEmpty()) return 1;
    return app.exec();
}
