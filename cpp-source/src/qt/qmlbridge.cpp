#include "qmlbridge.h"
#include "clientmodel.h"
#include "walletmodel.h"
#include "addresstablemodel.h"
#include "optionsmodel.h"
#include "bitcoinunits.h"
#include "guiutil.h"
#include "base58.h"
#include "init.h" // pwalletMain
#include "wallet.h"
#include "util.h"

#include <QClipboard>
#include <QGuiApplication>
#include <QSortFilterProxyModel>

static double toCoins(qint64 v) { return (double)v / 100000000.0; }

void QmlWalletBridge::setWalletModel(WalletModel *m)
{
    walletModel = m;
    if (!walletModel) return;
    connect(walletModel, SIGNAL(balanceChanged(qint64,qint64,qint64,qint64)), this, SLOT(refresh()));
    connect(walletModel, SIGNAL(encryptionStatusChanged(int)), this, SLOT(refresh()));
    refresh();
}

double QmlWalletBridge::balance() const { return walletModel ? toCoins(walletModel->getBalance()) : 0.0; }
double QmlWalletBridge::stake() const { return walletModel ? toCoins(walletModel->getStake()) : 0.0; }
double QmlWalletBridge::unconfirmed() const { return walletModel ? toCoins(walletModel->getUnconfirmedBalance()) : 0.0; }

void QmlWalletBridge::refresh()
{
    if (walletModel) {
        // Staking heuristic: stake > 0 or wallet unlocked for staking
        m_staking = walletModel->getEncryptionStatus() != WalletModel::Locked && walletModel->getStake() > 0;
        m_locked = walletModel->getEncryptionStatus() == WalletModel::Locked;
        // pick latest receiving address
        AddressTableModel *am = walletModel->getAddressTableModel();
        if (am) {
            int rows = am->rowCount(QModelIndex());
            for (int i = rows - 1; i >= 0; --i) {
                QModelIndex idx = am->index(i, 1);
                QString type = am->data(idx, AddressTableModel::TypeRole).toString();
                if (type == AddressTableModel::Receive) {
                    m_receiveAddress = am->data(idx, Qt::UserRole + 2).toString();
                    break;
                }
            }
        }
    }
    emit changed();
}

void QmlWalletBridge::setStatus(const QString &s) { m_statusMessage = s; emit statusMessageChanged(); }

QString QmlWalletBridge::newAddress(const QString &label)
{
    if (!walletModel) return QString();
    AddressTableModel *am = walletModel->getAddressTableModel();
    if (!am) return QString();
    QString addr = am->addRow(AddressTableModel::Receive, label.isEmpty() ? QString("Receive") : label, "");
    if (addr.isEmpty()) {
        setStatus("Could not generate address (is wallet locked?).");
    } else {
        m_receiveAddress = addr;
        setStatus("New receive address created.");
        emit changed();
    }
    return addr;
}

QString QmlWalletBridge::sendToAddress(const QString &address, const QString &amount, const QString &label)
{
    if (!walletModel) return "No wallet loaded.";
    if (!walletModel->validateAddress(address)) { setStatus("Invalid address."); return "Invalid address."; }

    bool ok = false;
    qint64 sats = 0;
    // parse as COIN units
    double d = amount.toDouble(&ok);
    if (!ok || d <= 0.0) { setStatus("Invalid amount."); return "Invalid amount."; }
    sats = (qint64)(d * 100000000.0 + 0.5);

    SendCoinsRecipient rcp;
    rcp.address = address;
    rcp.label = label;
    rcp.amount = sats;

    QList<SendCoinsRecipient> recipients;
    recipients.append(rcp);

    WalletModel::SendCoinsReturn ret = walletModel->sendCoins(recipients);
    QString msg;
    switch (ret.status) {
    case WalletModel::OK: msg = "Transaction sent."; break;
    case WalletModel::InvalidAmount: msg = "Invalid amount."; break;
    case WalletModel::InvalidAddress: msg = "Invalid address."; break;
    case WalletModel::AmountExceedsBalance: msg = "Amount exceeds balance."; break;
    case WalletModel::AmountWithFeeExceedsBalance: msg = "Amount + fee exceeds balance."; break;
    case WalletModel::DuplicateAddress: msg = "Duplicate address."; break;
    case WalletModel::TransactionCreationFailed: msg = "Transaction creation failed (is wallet unlocked?)."; break;
    case WalletModel::TransactionCommitFailed: msg = "Transaction commit failed."; break;
    case WalletModel::Aborted: msg = "Transaction aborted."; break;
    default: msg = "Send failed."; break;
    }
    setStatus(msg);
    refresh();
    return msg;
}

bool QmlWalletBridge::unlock(const QString &passphrase, bool forStakingOnly)
{
    if (!walletModel) return false;
    SecureString str(passphrase.toStdString());
    if (forStakingOnly) {
        // Match legacy behavior: unlock only for staking
        if (!walletModel->setWalletLocked(false, str)) {
            setStatus("Wrong passphrase.");
            return false;
        }
        fWalletUnlockStakingOnly = true;
        setStatus("Wallet unlocked for staking.");
        refresh();
        return true;
    }
    bool ok = walletModel->setWalletLocked(false, str);
    if (ok) { fWalletUnlockStakingOnly = false; setStatus("Wallet unlocked."); }
    else setStatus("Wrong passphrase.");
    refresh();
    return ok;
}

void QmlWalletBridge::lock()
{
    if (!walletModel) return;
    walletModel->setWalletLocked(true);
    setStatus("Wallet locked.");
    refresh();
}

QString QmlWalletBridge::copyReceiveAddress()
{
    if (m_receiveAddress.isEmpty()) return QString();
    QGuiApplication::clipboard()->setText(m_receiveAddress);
    setStatus("Address copied.");
    return m_receiveAddress;
}

QString QmlWalletBridge::backupWallet(const QString &path)
{
    if (!walletModel) { setStatus("No wallet loaded."); return "No wallet loaded."; }
    QString p = path;
    if (p.startsWith("file://")) p = p.mid(7);
    if (p.isEmpty()) { setStatus("No backup path selected."); return "No backup path selected."; }
    bool ok = walletModel->backupWallet(p);
    if (ok) setStatus("Wallet backup saved.");
    else setStatus("Backup failed.");
    return ok ? "Wallet backup saved." : "Backup failed.";
}

QString QmlWalletBridge::aboutText() const
{
    return QString("Unify Wallet

A modern Qt/QML interface for the Unify network.

Use 'Backup wallet' to save an encrypted copy of wallet.dat.
Keep backups offline and protect your passphrase.");
}

void QmlClientBridge::setClientModel(ClientModel *m)
{
    clientModel = m;
    if (!clientModel) return;
    m_version = clientModel->formatFullVersion();
    connect(clientModel, SIGNAL(numConnectionsChanged(int)), this, SLOT(setNumConnections(int)));
    connect(clientModel, SIGNAL(numBlocksChanged(int,int)), this, SLOT(setNumBlocks(int,int)));
    m_connections = clientModel->getNumConnections();
    m_blocks = clientModel->getNumBlocks();
    emit changed();
}

void QmlClientBridge::setNumConnections(int n) { m_connections = n; emit changed(); }
void QmlClientBridge::setNumBlocks(int n, int) { m_blocks = n; emit changed(); }

ReceiveAddressFilterProxy::ReceiveAddressFilterProxy(QObject *parent)
    : QSortFilterProxyModel(parent)
{
    setFilterRole(AddressTableModel::TypeRole);
    setFilterFixedString(AddressTableModel::Receive);
}
