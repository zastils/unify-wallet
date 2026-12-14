#include "qmlbridge.h"
#include "clientmodel.h"
#include "walletmodel.h"
#include "bitcoinunits.h"

void QmlWalletBridge::setWalletModel(WalletModel *m)
{
    walletModel = m;
    if (!walletModel) return;
    connect(walletModel, SIGNAL(balanceChanged(qint64,qint64,qint64)), this, SLOT(refresh()));
    refresh();
}

static double toCoins(qint64 v) { return (double)v / 100000000.0; }

double QmlWalletBridge::balance() const { return walletModel ? toCoins(walletModel->getBalance()) : 0.0; }
double QmlWalletBridge::stake() const { return walletModel ? toCoins(walletModel->getStake()) : 0.0; }
double QmlWalletBridge::unconfirmed() const { return walletModel ? toCoins(walletModel->getUnconfirmedBalance()) : 0.0; }

void QmlWalletBridge::refresh() { emit changed(); }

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
