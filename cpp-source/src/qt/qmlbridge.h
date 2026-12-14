#ifndef UNIFY_QMLBRIDGE_H
#define UNIFY_QMLBRIDGE_H

#include <QObject>
#include <QString>

class ClientModel;
class WalletModel;

class QmlWalletBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(double balance READ balance NOTIFY changed)
    Q_PROPERTY(double stake READ stake NOTIFY changed)
    Q_PROPERTY(double unconfirmed READ unconfirmed NOTIFY changed)
    Q_PROPERTY(bool staking READ staking NOTIFY changed)
public:
    explicit QmlWalletBridge(QObject *parent = nullptr) : QObject(parent) {}
    void setWalletModel(WalletModel *m);
    double balance() const;
    double stake() const;
    double unconfirmed() const;
    bool staking() const { return m_staking; }
signals:
    void changed();
public slots:
    void refresh();
private:
    WalletModel *walletModel = nullptr;
    bool m_staking = false;
};

class QmlClientBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int connections READ connections NOTIFY changed)
    Q_PROPERTY(int blocks READ blocks NOTIFY changed)
    Q_PROPERTY(QString version READ version NOTIFY changed)
public:
    explicit QmlClientBridge(QObject *parent = nullptr) : QObject(parent) {}
    void setClientModel(ClientModel *m);
    int connections() const { return m_connections; }
    int blocks() const { return m_blocks; }
    QString version() const { return m_version; }
signals:
    void changed();
public slots:
    void setNumConnections(int n);
    void setNumBlocks(int n, int);
private:
    ClientModel *clientModel = nullptr;
    int m_connections = 0;
    int m_blocks = 0;
    QString m_version;
};

#endif
