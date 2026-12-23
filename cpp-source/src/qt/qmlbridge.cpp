#include "qmlbridge.h"
#include "net.h"
#include "main.h"
#include "bloom.h"
#include "wallet.h"
#include "clientmodel.h"
#include "walletmodel.h"
#include "addresstablemodel.h"
#include "optionsmodel.h"
#include "bitcoinunits.h"
#include "guiutil.h"
extern std::string strSPVLoadStatus;
#include "base58.h"
#include "init.h" // pwalletMain
#include "wallet.h"
#include "util.h"
#include "bitcoinrpc.h"

#include <QClipboard>
#include <QGuiApplication>
#include <QDir>
#include <QFile>
#include <QIODevice>
#include <zlib.h>
#include <QSortFilterProxyModel>
#include <QFile>
#include <QFileInfo>
#include <QUrl>
#include <thread>

static double toCoins(qint64 v) { return (double)v / 100000000.0; }

void QmlWalletBridge::setWalletModel(WalletModel *m)
{
    walletModel = m;
    if (!walletModel) return;
    connect(walletModel, SIGNAL(balanceChanged(qint64,qint64,qint64,qint64)), this, SLOT(refresh()));
    connect(walletModel, SIGNAL(encryptionStatusChanged(int)), this, SLOT(refresh()));
    extern bool fSPV;
    extern bool fSPVHeadersLoaded;
    if (fSPV && !fSPVHeadersLoaded) {
        fSPVHeadersLoaded = true;
        std::thread([this](){
            // Auto-import bootstrap from Downloads only on fresh data (no existing headers checkpoint)
            try {
                boost::filesystem::path existing = GetDataDir() / "spvheaders.dat";
                bool hasExisting = boost::filesystem::exists(existing) && boost::filesystem::file_size(existing) > 1024*1024;
                if (!hasExisting) {
                    QString msg = this->importBootstrap();
                    if (msg.startsWith("Imported bootstrap"))
                        printf("SPV: auto-imported bootstrap: %s\n", msg.toStdString().c_str());
                }
            } catch (...) {}
            LoadSPVHeaders();
        }).detach();
        std::thread([](){
            MilliSleep(45000);
            if (!pwalletMain) return;
            int nTx=0,nHB=0,nProof=0,nMapped=0;
            {
                LOCK(pwalletMain->cs_wallet);
                nTx=(int)pwalletMain->mapWallet.size();
                for (auto &it: pwalletMain->mapWallet) {
                    if (it.second.hashBlock!=0) nHB++;
                    if (!it.second.vMerkleBranch.empty()) nProof++;
                }
            }
            { extern std::map<uint256,uint256> mapSPVTxBlock; extern CCriticalSection cs_spvtx; LOCK(cs_spvtx); nMapped=(int)mapSPVTxBlock.size(); }
            int64_t nBal=pwalletMain->GetBalance();
            int64_t nUnconf=pwalletMain->GetUnconfirmedBalance();
            int64_t nImm=pwalletMain->GetImmatureBalance();
            printf("SPV: walletdiag tx=%d hashBlock=%d proofTx=%d mapTx=%d bal=%lld unconf=%lld imm=%lld\n", nTx,nHB,nProof,nMapped,(long long)nBal,(long long)nUnconf,(long long)nImm);
        }).detach();
    }
    refresh();
}

double QmlWalletBridge::balance() const { return walletModel ? toCoins(walletModel->getBalance()) : 0.0; }
double QmlWalletBridge::stake() const { return walletModel ? toCoins(walletModel->getStake()) : 0.0; }
double QmlWalletBridge::unconfirmed() const { return walletModel ? toCoins(walletModel->getUnconfirmedBalance()) : 0.0; }

void QmlWalletBridge::refresh()
{
    if (walletModel) {
        // Staking heuristic: stake > 0 or wallet unlocked for staking (never in SPV)
        extern bool fSPV;
        m_staking = !fSPV && walletModel->getEncryptionStatus() != WalletModel::Locked && walletModel->getStake() > 0;
        m_locked = walletModel->getEncryptionStatus() == WalletModel::Locked;
        // pick latest receiving address
        AddressTableModel *am = walletModel->getAddressTableModel();
        if (am) {
            int rows = am->rowCount(QModelIndex());
            for (int i = rows - 1; i >= 0; --i) {
                QModelIndex idx = am->index(i, AddressTableModel::Address, QModelIndex());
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

QString QmlWalletBridge::spvLoadStatus() const
{
    return QString::fromStdString(strSPVLoadStatus);
}

QString QmlWalletBridge::copyReceiveAddress()
{
    if (m_receiveAddress.isEmpty()) return QString();
    QGuiApplication::clipboard()->setText(m_receiveAddress);
    setStatus("Address copied.");
    return m_receiveAddress;
}

void QmlWalletBridge::selectReceiveAddress(const QString &addr)
{
    if (addr.isEmpty()) return;
    m_receiveAddress = addr;
    setStatus("Receive address selected.");
    emit changed();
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

QString QmlWalletBridge::importWalletFile(const QString &sourcePath)
{
    QString src = sourcePath.trimmed();
    if (src.startsWith("file://")) src = QUrl(src).toLocalFile();
    if (src.isEmpty()) return QString("Enter path to wallet.dat");
    QFileInfo fi(src);
    if (!fi.exists() || !fi.isFile()) return QString("File not found: %1").arg(src);

    QString dest = QString::fromStdString((GetDataDir() / "wallet.dat").string());
    QString backup = QString::fromStdString((GetDataDir() / "wallet.dat.before-import.bak").string());
    if (QFile::exists(backup)) QFile::remove(backup);
    if (QFile::exists(dest) && !QFile::copy(dest, backup))
        return QString("Import failed: could not backup current wallet");
    if (QFile::exists(dest)) QFile::remove(dest);
    if (!QFile::copy(src, dest))
        return QString("Import failed: could not copy file (check permissions/path)");
    QFile::setPermissions(dest, QFileDevice::ReadOwner | QFileDevice::WriteOwner);
    return QString("Wallet imported. Close app completely and reopen it, then wait for sync (or use Debug/Network rescan if needed). Backup: %1").arg(backup);
}

QString QmlWalletBridge::aboutText() const
{
    return QString("Unify Wallet\n\nA modern Qt/QML interface for the Unify network.\n\nUse 'Backup wallet' to save an encrypted copy of wallet.dat.\nKeep backups offline and protect your passphrase.");
}

static bool parseRpcCommandLine(std::vector<std::string> &args, const std::string &strCommand)
{
    enum CmdParseState { STATE_EATING_SPACES, STATE_ARGUMENT, STATE_SINGLEQUOTED, STATE_DOUBLEQUOTED, STATE_ESCAPE_OUTER, STATE_ESCAPE_DOUBLEQUOTED } state = STATE_EATING_SPACES;
    std::string curarg;
    for (char ch : strCommand) {
        switch(state) {
        case STATE_ARGUMENT:
        case STATE_EATING_SPACES:
            switch(ch) {
            case '"': state = STATE_DOUBLEQUOTED; break;
            case '\'': state = STATE_SINGLEQUOTED; break;
            case '\\': state = STATE_ESCAPE_OUTER; break;
            case ' ': case '\n': case '\t':
                if(state == STATE_ARGUMENT) { args.push_back(curarg); curarg.clear(); }
                state = STATE_EATING_SPACES; break;
            default: curarg += ch; state = STATE_ARGUMENT;
            }
            break;
        case STATE_SINGLEQUOTED:
            switch(ch) { case '\'': state = STATE_ARGUMENT; break; default: curarg += ch; } break;
        case STATE_DOUBLEQUOTED:
            switch(ch) { case '"': state = STATE_ARGUMENT; break; case '\\': state = STATE_ESCAPE_DOUBLEQUOTED; break; default: curarg += ch; } break;
        case STATE_ESCAPE_OUTER:
            curarg += ch; state = STATE_ARGUMENT; break;
        case STATE_ESCAPE_DOUBLEQUOTED:
            if(ch != '"' && ch != '\\') curarg += '\\';
            curarg += ch; state = STATE_DOUBLEQUOTED; break;
        }
    }
    switch(state) {
    case STATE_EATING_SPACES: return true;
    case STATE_ARGUMENT: args.push_back(curarg); return true;
    default: return false;
    }
}

QString QmlWalletBridge::executeRpc(const QString &command)
{
    std::vector<std::string> args;
    if(!parseRpcCommandLine(args, command.toStdString()))
        return QString("Parse error: unbalanced ' or \"");
    if(args.empty()) return QString();
    try {
        std::string strPrint;
        json_spirit::Value result = tableRPC.execute(
            args[0],
            RPCConvertValues(args[0], std::vector<std::string>(args.begin() + 1, args.end())));
        if (result.type() == json_spirit::null_type) strPrint = "";
        else if (result.type() == json_spirit::str_type) strPrint = result.get_str();
        else strPrint = json_spirit::write_string(result, true);
        return QString::fromStdString(strPrint);
    } catch (json_spirit::Object& objError) {
        try {
            int code = json_spirit::find_value(objError, "code").get_int();
            std::string message = json_spirit::find_value(objError, "message").get_str();
            return QString::fromStdString(message) + " (code " + QString::number(code) + ")";
        } catch(std::runtime_error &) {
            return QString::fromStdString(json_spirit::write_string(json_spirit::Value(objError), false));
        }
    } catch (std::exception& e) {
        return QString("Error: ") + QString::fromStdString(e.what());
    }
}

bool QmlWalletBridge::spvMode() const
{
    extern bool fSPV;
    return fSPV;
}

bool QmlWalletBridge::hasCheckpoint() const
{
    try {
        boost::filesystem::path p = GetDataDir() / "spvheaders.dat";
        return boost::filesystem::exists(p) && boost::filesystem::file_size(p) > 1024*1024;
    } catch (...) { return false; }
}

QString QmlWalletBridge::spvSaveStatus() const
{
    extern int64 nLastSPVSave;
    extern std::string strSPVSaveStatus;
    QString count = QString::fromStdString(strSPVSaveStatus);
    QString when;
    if (nLastSPVSave <= 0) when = QString("not saved");
    else {
        int64 secs = GetTime() - nLastSPVSave;
        if (secs < 60) when = QString("saved just now");
        else {
            int mins = (int)(secs / 60);
            if (mins < 60) when = QString("saved %1 min ago").arg(mins);
            else { int hrs = mins / 60; when = QString("saved %1 hr%2 ago").arg(hrs).arg(hrs == 1 ? "" : "s"); }
        }
    }
    if (count.isEmpty()) return when;
    // include count if present
    if (count.contains("saved ") || count.contains("save "))
        return when + " (" + count + ")";
    return when;
}

QString QmlWalletBridge::spvDebug() const
{
    extern bool fSPV;
    extern bool fSPVHeadersLoaded;
    if (fSPV && !fSPVHeadersLoaded) {
        fSPVHeadersLoaded = true;
        std::thread([](){ LoadSPVHeaders(); }).detach();
        std::thread([](){
            MilliSleep(45000);
            if (!pwalletMain) return;
            int nTx=0,nHB=0,nProof=0,nMapped=0;
            {
                LOCK(pwalletMain->cs_wallet);
                nTx=(int)pwalletMain->mapWallet.size();
                for (auto &it: pwalletMain->mapWallet) {
                    if (it.second.hashBlock!=0) nHB++;
                    if (!it.second.vMerkleBranch.empty()) nProof++;
                }
            }
            { extern std::map<uint256,uint256> mapSPVTxBlock; extern CCriticalSection cs_spvtx; LOCK(cs_spvtx); nMapped=(int)mapSPVTxBlock.size(); }
            int64_t nBal=pwalletMain->GetBalance();
            int64_t nUnconf=pwalletMain->GetUnconfirmedBalance();
            int64_t nImm=pwalletMain->GetImmatureBalance();
            printf("SPV: walletdiag tx=%d hashBlock=%d proofTx=%d mapTx=%d bal=%lld unconf=%lld imm=%lld\n", nTx,nHB,nProof,nMapped,(long long)nBal,(long long)nUnconf,(long long)nImm);
        }).detach();
    }
    // no heavy save/relink on UI thread
    extern int nSPVInv, nSPVMerkle, nSPVHeaders, nSPVTx;
    extern std::string strSPVStatus;
    if (!fSPV) return QString("SPV off");
    // (kick removed - was causing connection churn)
    int nPeers = 0; { LOCK(cs_vNodes); nPeers = (int)vNodes.size(); }
    extern std::string strSPVLoadStatus;
    extern std::map<uint256, uint256> mapSPVTxBlock;
    extern CCriticalSection cs_spvtx;
    extern std::map<int, CBlockHeader> mapSPVHeadersByHeight;
    extern CCriticalSection cs_spvheaders;
    int nMapTxBlock = 0;
    {
        LOCK(cs_spvtx);
        nMapTxBlock = (int)mapSPVTxBlock.size();
    }
    int nHdrMap = 0;
    {
        LOCK(cs_spvheaders);
        nHdrMap = (int)mapSPVHeadersByHeight.size();
    }
    // (self-heal removed from UI poll path - too heavy)
    int nWalletTx = 0, nWalletNoBlock = 0, nDepth=-1, nBlkHeight=-1;
    if (pwalletMain) {
        LOCK(pwalletMain->cs_wallet);
        nWalletTx = (int)pwalletMain->mapWallet.size();
        for (const auto &it : pwalletMain->mapWallet) {
            if (it.second.hashBlock == 0) nWalletNoBlock++;
            nDepth = it.second.GetDepthInMainChain();
            uint256 bh = it.second.hashBlock;
            {
                LOCK(cs_main);
                std::map<uint256, CBlockIndex*>::iterator mi = mapBlockIndex.find(bh);
                nBlkHeight = (mi != mapBlockIndex.end() && mi->second) ? mi->second->nHeight : -1;
            }
        }
    }
    return QString("SPV on | peers=%1 inv=%2 merkle=%3 headers=%4 tx=%5 | %6 | best=%7 | %8 | %9 | mapTx=%10 wtx=%11 noblk=%12 hdrMap=%13 depth=%14 bh=%15")
        .arg(nPeers).arg(nSPVInv).arg(nSPVMerkle).arg(nSPVHeaders).arg(nSPVTx)
        .arg(QString::fromStdString(strSPVStatus))
        .arg(nBestHeight)
        .arg(spvSaveStatus())
        .arg(QString::fromStdString(strSPVLoadStatus))
        .arg(nMapTxBlock).arg(nWalletTx).arg(nWalletNoBlock).arg(nHdrMap).arg(nDepth).arg(nBlkHeight);
}

QString QmlWalletBridge::addNode(const QString &node)
{
    std::string s = node.trimmed().toStdString();
    if (s.empty()) return QString("Enter an IP:port");
    // Add as persistent addnode + try immediate connect
    {
        LOCK(cs_vAddedNodes);
        if (std::find(vAddedNodes.begin(), vAddedNodes.end(), s) == vAddedNodes.end())
            vAddedNodes.push_back(s);
    }
    CAddress addr;
    CNode* pnode = ConnectNode(addr, s.c_str());
    if (pnode)
        return QString("Connecting to %1").arg(node.trimmed());
    return QString("Connect requested for %1 (will retry via addnode)").arg(node.trimmed());
}


static bool ExtractBootstrapTarGz(const QString &tarGzPath, const boost::filesystem::path &destDir, QString &err)
{
    gzFile gz = gzopen(tarGzPath.toLocal8Bit().constData(), "rb");
    if (!gz) { err = "Could not open bootstrap tar.gz"; return false; }

    bool gotHeaders = false;
    bool gotState = false;
    unsigned char buf[512];
    while (true) {
        int n = gzread(gz, buf, 512);
        if (n == 0) break;
        if (n != 512) { gzclose(gz); err = "Truncated tar.gz"; return false; }

        bool allZero = true;
        for (int i=0;i<512;i++) if (buf[i]!=0) { allZero=false; break; }
        if (allZero) break; // end of archive

        char name[101]; memcpy(name, buf, 100); name[100]=0;
        // size is octal at offset 124, 12 bytes
        char sizeOct[13]; memcpy(sizeOct, buf+124, 12); sizeOct[12]=0;
        unsigned long long size = strtoull(sizeOct, NULL, 8);
        char type = buf[156];
        std::string fname = name;
        // strip leading ./ or path
        size_t slash = fname.find_last_of('/');
        if (slash != std::string::npos) fname = fname.substr(slash+1);

        bool want = (type == 0 || type == '0') && (fname == "spvheaders.dat" || fname == "spvstate.dat");
        boost::filesystem::path outPath;
        if (want) outPath = destDir / fname;

        unsigned long long remaining = size;
        boost::filesystem::path tmpPath;
        FILE* out = NULL;
        if (want) {
            tmpPath = outPath; tmpPath += ".tmp";
            out = fopen(tmpPath.string().c_str(), "wb");
            if (!out) { gzclose(gz); err = "Could not write extracted file"; return false; }
        }

        while (remaining > 0) {
            int toRead = (int)std::min<unsigned long long>(remaining, sizeof(buf));
            int r = gzread(gz, buf, toRead);
            if (r <= 0) { if (out) { fclose(out); boost::filesystem::remove(tmpPath); } gzclose(gz); err = "Unexpected EOF in tar.gz"; return false; }
            if (out) {
                if (fwrite(buf, 1, r, out) != (size_t)r) { fclose(out); boost::filesystem::remove(tmpPath); gzclose(gz); err = "Write failed"; return false; }
            }
            remaining -= r;
        }
        // skip tar padding
        unsigned long long pad = (512 - (size % 512)) % 512;
        while (pad > 0) {
            int toRead = (int)std::min<unsigned long long>(pad, sizeof(buf));
            int r = gzread(gz, buf, toRead);
            if (r <= 0) break;
            pad -= r;
        }
        if (out) {
            fclose(out);
            try { if (boost::filesystem::exists(outPath)) boost::filesystem::remove(outPath); } catch (...) {}
            boost::filesystem::rename(tmpPath, outPath);
            if (fname == "spvheaders.dat") gotHeaders = true;
            if (fname == "spvstate.dat") gotState = true;
        }
    }
    gzclose(gz);
    if (!gotHeaders) { err = "spvheaders.dat not found in tar.gz"; return false; }
    if (!gotState) { /* ok */ }
    return true;
}
QString QmlWalletBridge::importBootstrap()
{
    // Look for extracted bootstrap files in common Download locations
    QStringList dirs = {
        "/storage/emulated/0/Download",
        "/sdcard/Download",
        "/storage/self/primary/Download",
        QDir::homePath() + "/Download",
        QDir::homePath()
    };
    QString foundHeaders;
    QString foundState;
    QString foundTar;
    for (const QString &d : dirs) {
        QDir dir(d);
        if (!dir.exists()) continue;
        if (foundHeaders.isEmpty() && dir.exists("spvheaders.dat")) foundHeaders = dir.filePath("spvheaders.dat");
        if (foundState.isEmpty() && dir.exists("spvstate.dat")) foundState = dir.filePath("spvstate.dat");
        if (foundTar.isEmpty() && dir.exists("unify-spv-bootstrap.tar.gz")) foundTar = dir.filePath("unify-spv-bootstrap.tar.gz");
    }
    if (foundHeaders.isEmpty() && !foundTar.isEmpty()) {
        boost::filesystem::path destDir = GetDataDir();
        try { boost::filesystem::create_directories(destDir); } catch (...) {}
        QString err;
        if (!ExtractBootstrapTarGz(foundTar, destDir, err))
            return "Bootstrap extract failed: " + err;
        // rename imported tar.gz
        QString renamed = foundTar + ".imported";
        QFile::remove(renamed);
        QFile::rename(foundTar, renamed);
        extern bool fSPVHeadersLoaded;
        fSPVHeadersLoaded = false;
        return "Imported bootstrap from " + foundTar + ". Close and reopen the wallet to apply.";
    }

    // Also accept a direct path in common locations for the full bundle name
    if (foundHeaders.isEmpty())
        return "No bootstrap found. Put spvheaders.dat (and spvstate.dat) in Download, then tap Import again.";

    boost::filesystem::path destDir = GetDataDir();
    try { boost::filesystem::create_directories(destDir); } catch (...) {}

    auto copyFile = [](const QString &src, const boost::filesystem::path &dst) -> bool {
        QFile in(src);
        if (!in.open(QIODevice::ReadOnly)) return false;
        boost::filesystem::path tmp = dst; tmp += ".tmp";
        QFile out(QString::fromStdString(tmp.string()));
        if (!out.open(QIODevice::WriteOnly)) { in.close(); return false; }
        while (!in.atEnd()) {
            QByteArray chunk = in.read(1024 * 1024);
            if (chunk.isEmpty()) break;
            if (out.write(chunk) != chunk.size()) { out.close(); in.close(); out.remove(); return false; }
        }
        out.flush(); out.close(); in.close();
        try { if (boost::filesystem::exists(dst)) boost::filesystem::remove(dst); } catch (...) {}
        try { boost::filesystem::rename(tmp, dst); } catch (...) { QFile::remove(QString::fromStdString(tmp.string())); return false; }
        return true;
    };

    boost::filesystem::path dstHeaders = destDir / "spvheaders.dat";
    if (!copyFile(foundHeaders, dstHeaders))
        return "Failed to copy spvheaders.dat. Check storage permissions.";

    bool stateCopied = false;
    if (!foundState.isEmpty()) {
        stateCopied = copyFile(foundState, destDir / "spvstate.dat");
    }

    // Rename source files to prevent repeated auto-import
    QFile::remove(foundHeaders + ".imported");
    QFile::rename(foundHeaders, foundHeaders + ".imported");
    if (!foundState.isEmpty() && stateCopied) {
        QFile::remove(foundState + ".imported");
        QFile::rename(foundState, foundState + ".imported");
    }

    // Reset in-memory SPV load state so next startup/load can use it cleanly
    extern bool fSPVHeadersLoaded;
    fSPVHeadersLoaded = false;

    QString msg = "Imported bootstrap from " + foundHeaders;
    if (stateCopied) msg += " (+ spvstate.dat)";
    else msg += " (spvstate.dat not found, ok)";
    msg += ". Close and reopen the wallet to apply.";
    return msg;
}

QString QmlWalletBridge::requestSPVRescan()
{
    extern bool fSPV;
    extern std::map<uint256, uint256> mapSPVTxBlock;
    extern CCriticalSection cs_spvtx;
    if (!fSPV) return QString("Not in SPV mode");
    if (!pindexGenesisBlock) return QString("Genesis block not ready");

    int nPeers = 0;
    {
        LOCK(cs_vNodes);
        nPeers = (int)vNodes.size();
    }

    // Non-destructive rescan: relink txs to known blocks, reload filter, request missing blocks.
    if (pwalletMain)
    {
        std::map<uint256,uint256> txBlockCopy;
        { LOCK(cs_spvtx); txBlockCopy = mapSPVTxBlock; }
        LOCK(pwalletMain->cs_wallet);
        for (auto &it : pwalletMain->mapWallet)
        {
            auto mi = txBlockCopy.find(it.first);
            if (mi != txBlockCopy.end())
                it.second.hashBlock = mi->second;
        }
    }

    // Rebuild and resend bloom filter with wallet keys
    CBloomFilter filter(50000, 0.0001, GetRand((uint64_t)-1), BLOOM_UPDATE_P2PUBKEY_ONLY);
    unsigned int nKeys = 0;
    unsigned int nBook = 0;
    unsigned int nTx = 0;
    if (pwalletMain)
    {
        LOCK(pwalletMain->cs_wallet);
        nTx = (unsigned)pwalletMain->mapWallet.size();
        std::set<CKeyID> setKeys;
        pwalletMain->GetKeys(setKeys);
        for (const CKeyID& keyID : setKeys) {
            filter.insert(std::vector<unsigned char>(keyID.begin(), keyID.end()));
            // also insert pubkey
            CPubKey pubkey;
            if (pwalletMain->GetPubKey(keyID, pubkey))
                filter.insert(std::vector<unsigned char>(pubkey.begin(), pubkey.end()));
            nKeys++;
        }
        for (const auto& item : pwalletMain->mapAddressBook)
        {
            CKeyID keyID;
            if (CBitcoinAddress(item.first).GetKeyID(keyID))
            {
                filter.insert(std::vector<unsigned char>(keyID.begin(), keyID.end()));
                nBook++;
            }
        }
        printf("SPV: rescan filter keys=%u addrbook=%u walletTx=%u\n", nKeys, nBook, nTx);
    }

    int n = 0;
    {
        LOCK(cs_vNodes);
        for (CNode* pnode : vNodes)
        {
            {
                LOCK(pnode->cs_filter);
                delete pnode->pfilter;
                pnode->pfilter = new CBloomFilter(filter);
                pnode->fRelayTxes = true;
            }
            pnode->PushMessage("filterload", filter);
            pnode->PushGetBlocks(pindexGenesisBlock, uint256(0));
            n++;
        }
    }
    SaveSPVHeaders(false);
    return QString("SPV resync requested from genesis (%1 peer(s), %2 keys, %3 addrbook, %4 walletTx). Relinked txs without resetting chain.").arg(n).arg(nKeys).arg(nBook).arg(nTx);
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

bool ReceiveAddressFilterProxy::filterAcceptsRow(int sourceRow, const QModelIndex &sourceParent) const
{
    QModelIndex index = sourceModel()->index(sourceRow, 0, sourceParent);
    QString type = index.data(AddressTableModel::TypeRole).toString();
    return type == AddressTableModel::Receive;
}

void QmlWalletBridge::setTxProxy(QObject *p) { m_txProxy = p; }
void QmlWalletBridge::nextTxPage() { if (m_txProxy) { static_cast<TxLimitProxy*>(m_txProxy)->nextPage(); emit changed(); } }
void QmlWalletBridge::prevTxPage() { if (m_txProxy) { static_cast<TxLimitProxy*>(m_txProxy)->prevPage(); emit changed(); } }
int QmlWalletBridge::txPage() const { return m_txProxy ? static_cast<TxLimitProxy*>(m_txProxy)->page() : 0; }
int QmlWalletBridge::txTotal() const { return m_txProxy ? static_cast<TxLimitProxy*>(m_txProxy)->totalRows() : 0; }
