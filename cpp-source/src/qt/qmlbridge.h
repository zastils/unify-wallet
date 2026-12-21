#ifndef UNIFY_QMLBRIDGE_H
#define UNIFY_QMLBRIDGE_H

#include <QObject>
#include <QString>
#include <QSortFilterProxyModel>

class ClientModel;
class WalletModel;
class OptionsModel;

class TxSortProxy : public QSortFilterProxyModel {
public:
    explicit TxSortProxy(QObject* parent=nullptr):QSortFilterProxyModel(parent){ setDynamicSortFilter(true); }
protected:
    bool lessThan(const QModelIndex &left, const QModelIndex &right) const override {
        QVariant l = sourceModel()->data(sourceModel()->index(left.row(), 1), Qt::EditRole);
        QVariant r = sourceModel()->data(sourceModel()->index(right.row(), 1), Qt::EditRole);
        return l.toLongLong() > r.toLongLong(); // newest first
    }
};

class TxLimitProxy : public QSortFilterProxyModel {
public:
    explicit TxLimitProxy(QObject* parent=nullptr):QSortFilterProxyModel(parent){ setDynamicSortFilter(true); }
    int page() const { return m_page; }
    int pageSize() const { return 20; }
    int totalRows() const { return sourceModel() ? sourceModel()->rowCount() : 0; }
    void nextPage() { if ((m_page+1)*20 < totalRows()) { m_page++; invalidateFilter(); } }
    void prevPage() { if (m_page>0) { m_page--; invalidateFilter(); } }
protected:
    bool filterAcceptsRow(int source_row, const QModelIndex&) const override {
        int start = m_page * 20;
        return source_row >= start && source_row < start + 20;
    }
private:
    int m_page = 0;
};

class QmlWalletBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(double balance READ balance NOTIFY changed)
    Q_PROPERTY(double stake READ stake NOTIFY changed)
    Q_PROPERTY(double unconfirmed READ unconfirmed NOTIFY changed)
    Q_PROPERTY(bool staking READ staking NOTIFY changed)
    Q_PROPERTY(bool locked READ locked NOTIFY changed)
    Q_PROPERTY(QString receiveAddress READ receiveAddress NOTIFY changed)
    Q_PROPERTY(QString spvLoadStatus READ spvLoadStatus NOTIFY changed)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY statusMessageChanged)
public:
    explicit QmlWalletBridge(QObject *parent = nullptr) : QObject(parent) {}
    void setWalletModel(WalletModel *m);
    double balance() const;
    double stake() const;
    double unconfirmed() const;
    bool staking() const { return m_staking; }
    bool locked() const { return m_locked; }
    QString receiveAddress() const { return m_receiveAddress; }
    QString spvLoadStatus() const;
    QString statusMessage() const { return m_statusMessage; }

    Q_INVOKABLE QString newAddress(const QString &label);
    Q_INVOKABLE QString sendToAddress(const QString &address, const QString &amount, const QString &label);
    Q_INVOKABLE bool unlock(const QString &passphrase, bool forStakingOnly);
    Q_INVOKABLE void lock();
    Q_INVOKABLE QString copyReceiveAddress();
    Q_INVOKABLE QString backupWallet(const QString &path);
    Q_INVOKABLE QString aboutText() const;
    Q_INVOKABLE QString executeRpc(const QString &command);
    Q_INVOKABLE QString requestSPVRescan();
    Q_INVOKABLE QString importBootstrap();
    Q_INVOKABLE void selectReceiveAddress(const QString &addr);
    Q_INVOKABLE void nextTxPage();
    Q_INVOKABLE void prevTxPage();
    Q_PROPERTY(int txPage READ txPage NOTIFY changed)
    Q_PROPERTY(int txTotal READ txTotal NOTIFY changed)
    int txPage() const;
    int txTotal() const;
    void setTxProxy(QObject *p);
    Q_INVOKABLE QString importWalletFile(const QString &sourcePath);
    Q_INVOKABLE QString addNode(const QString &node);
    Q_INVOKABLE QString spvDebug() const;
    Q_PROPERTY(bool spvMode READ spvMode CONSTANT)
    Q_PROPERTY(bool hasCheckpoint READ hasCheckpoint NOTIFY changed)
    Q_PROPERTY(QString spvSaveStatus READ spvSaveStatus NOTIFY changed)
    bool spvMode() const;
    bool hasCheckpoint() const;
    QString spvSaveStatus() const;

signals:
    void changed();
    void statusMessageChanged();
public slots:
    void refresh();
private:
    void setStatus(const QString &s);
    WalletModel *walletModel = nullptr;
    bool m_staking = false;
    bool m_locked = true;
    QString m_receiveAddress;
    QString m_statusMessage;
    QObject *m_txProxy = nullptr;
};

class QmlClientBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int connections READ connections NOTIFY changed)
    Q_PROPERTY(int blocks READ blocks NOTIFY changed)
    Q_PROPERTY(QString version READ version NOTIFY changed)
    Q_PROPERTY(bool syncing READ syncing NOTIFY changed)
public:
    explicit QmlClientBridge(QObject *parent = nullptr) : QObject(parent) {}
    void setClientModel(ClientModel *m);
    int connections() const { return m_connections; }
    int blocks() const { return m_blocks; }
    QString version() const { return m_version; }
    bool syncing() const { return m_syncing; }
signals:
    void changed();
public slots:
    void setNumConnections(int n);
    void setNumBlocks(int n, int);
private:
    ClientModel *clientModel = nullptr;
    int m_connections = 0;
    int m_blocks = 0;
    bool m_syncing = false;
    QString m_version;
};

// Shows only receiving addresses from AddressTableModel
class ReceiveAddressFilterProxy : public QSortFilterProxyModel
{
    Q_OBJECT
public:
    explicit ReceiveAddressFilterProxy(QObject *parent = nullptr);
protected:
    bool filterAcceptsRow(int sourceRow, const QModelIndex &sourceParent) const override;
};

#endif
