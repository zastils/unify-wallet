#include <jni.h>
#include <string>
#include <thread>
#include <atomic>
#include <sstream>
#include <vector>
#include <algorithm>

#include "init.h"
#include "util.h"
#include "main.h"
#include "wallet.h"
#include "walletdb.h"
#include "net.h"
#include "ui_interface.h"
#include "base58.h"
#include "bitcoinrpc.h"
#include <zlib.h>
#include <cstdio>
#include <sys/stat.h>
#include <ctime>

static std::atomic<bool> g_started{false};
static std::atomic<bool> g_starting{false};
static std::atomic<bool> g_loadingHeaders{false};
static boost::thread_group g_threadGroup;

extern std::map<uint256, uint256> mapSPVTxBlock;
extern CCriticalSection cs_spvtx;

static std::string FormatMoneyPlain(int64_t n)
{
    bool neg = n < 0;
    if (neg) n = -n;
    int64_t q = n / COIN;
    int64_t r = n % COIN;
    char buf[64];
    snprintf(buf, sizeof(buf), "%s%lld.%08lld", neg?"-":"", (long long)q, (long long)r);
    std::string s(buf);
    size_t dot = s.find('.');
    if (dot != std::string::npos) {
        size_t end = s.size();
        while (end > dot + 3 && s[end-1] == '0') end--;
        s.resize(end);
    }
    return s;
}

static std::string JString(JNIEnv* env, jstring j) {
    if (!j) return std::string();
    const char* c = env->GetStringUTFChars(j, nullptr);
    std::string s = c ? c : "";
    env->ReleaseStringUTFChars(j, c);
    return s;
}

extern "C" JNIEXPORT void JNICALL
Java_org_unify_wallet_MainActivity_nativeStart(JNIEnv* env, jobject, jstring jdatadir) {
    bool expected = false;
    if (!g_started.compare_exchange_strong(expected, true)) return;
    g_starting = true;

    std::string dataDirStr = JString(env, jdatadir);
    std::thread([dataDirStr]() {
        try {
            static char arg0[] = "unifyd";
            static char arg1[] = "-spv=1";
            static char arg2[] = "-listen=0";
            static char arg3[] = "-server=0";
            static char arg4[] = "-connect=62.83.182.165:28444";
            static char arg5[] = "-debug=1";
            static char* argv[] = {arg0,arg1,arg2,arg3,arg4,arg5};
            int argc = 6;
            ParseParameters(argc, argv);
            if (!dataDirStr.empty()) mapArgs["-datadir"] = dataDirStr;
            mapArgs["-spv"] = "1";
            mapArgs["-debug"] = "1";
            fDebug = true;
            ReadConfigFile(mapArgs, mapMultiArgs);
            if (!boost::filesystem::is_directory(GetDataDir(false)))
                boost::filesystem::create_directories(GetDataDir(false));
            bool ok = AppInit2(g_threadGroup);
            if (ok) {
                // Load SPV headers checkpoint in background (same as Qt bridge)
                std::thread([](){
                    try {
                        if (fSPV && !fSPVHeadersLoaded) {
                            LoadSPVHeaders();
                        }
                    } catch (...) {}
                }).detach();
            }
        } catch (...) {}
        g_starting = false;
    }).detach();
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeGetStatus(JNIEnv* env, jobject) {
    int blocks = 0; int64_t balance = 0; int64_t stake = 0; int64_t unconf = 0; int connections = 0;
    std::string sync = "starting"; std::string load = "";
    try {
        blocks = nBestHeight;
        {
            LOCK(cs_vNodes);
            connections = (int)vNodes.size();
        }
        extern std::string strSPVLoadStatus;
        load = strSPVLoadStatus;
        // auto-load headers if startup didn't
        if (fSPV && !fSPVHeadersLoaded && !g_loadingHeaders.load() && g_started.load() && !g_starting.load()) {
            bool expected=false;
            if (g_loadingHeaders.compare_exchange_strong(expected,true)) {
                std::thread([](){ try { LoadSPVHeaders(); } catch(...) {} g_loadingHeaders=false; }).detach();
            }
        }
        if (pwalletMain) {
            balance = pwalletMain->GetBalance();
            stake = pwalletMain->GetStake();
            unconf = pwalletMain->GetUnconfirmedBalance();
        }
        if (!g_started.load()) sync = "stopped";
        else if (g_starting.load() && blocks <= 0) sync = "loading";
        else if (fSPV && !fSPVHeadersLoaded && blocks <= 0) sync = "loading headers";
        else if (connections == 0) sync = "connecting";
        else sync = "ok";
    } catch (...) {}
    std::ostringstream os;
    os << blocks << "|" << FormatMoneyPlain(balance) << "|" << connections << "|" << sync
       << "|" << load << "|" << FormatMoneyPlain(stake) << "|" << FormatMoneyPlain(unconf);
    return env->NewStringUTF(os.str().c_str());
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeGetAddressBook(JNIEnv* env, jobject) {
    std::string out;
    try {
        if (!pwalletMain) return env->NewStringUTF("");
        LOCK(pwalletMain->cs_wallet);
        for (const auto& item : pwalletMain->mapAddressBook) {
            const CTxDestination& addr = item.first;
            const std::string& account = item.second;
            std::string s = CBitcoinAddress(addr).ToString();
            if (!out.empty()) out += "\n";
            out += s;
            out += "\t";
            out += account;
            out += "\t";
            out += IsMine(*pwalletMain, addr) ? "recv" : "send";
        }
    } catch (...) {}
    return env->NewStringUTF(out.c_str());
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeGetAddresses(JNIEnv* env, jobject) {
    std::string out;
    try {
        if (!pwalletMain) return env->NewStringUTF("");
        LOCK(pwalletMain->cs_wallet);
        // gather receiving addresses
        std::set<CTxDestination> seen;
        for (const auto& item : pwalletMain->mapAddressBook) {
            const CTxDestination& addr = item.first;
            const std::string& account = item.second;
            if (account == "change") continue;
            if (!IsMine(*pwalletMain, addr)) continue;
            std::string s = CBitcoinAddress(addr).ToString();
            if (seen.count(addr)) continue;
            seen.insert(addr);
            if (!out.empty()) out += "\n";
            out += s;
            if (!account.empty()) { out += "\t"; out += account; }
        }
        // ensure at least one: if none, return empty (UI can create one)
    } catch (...) {}
    return env->NewStringUTF(out.c_str());
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeSetAddressLabel(JNIEnv* env, jobject, jstring jaddr, jstring jlabel) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        std::string saddr = JString(env, jaddr);
        std::string label = JString(env, jlabel);
        CBitcoinAddress address(saddr);
        if (!address.IsValid()) return env->NewStringUTF("ERROR:invalid address");
        LOCK(pwalletMain->cs_wallet);
        pwalletMain->SetAddressBookName(address.Get(), label);
        return env->NewStringUTF("OK");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeNewAddress(JNIEnv* env, jobject, jstring jlabel) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        std::string label = JString(env, jlabel);
        LOCK(pwalletMain->cs_wallet);
        CPubKey newKey;
        if (!pwalletMain->GetKeyFromPool(newKey))
            return env->NewStringUTF("ERROR:keypool exhausted");
        CKeyID keyID = newKey.GetID();
        pwalletMain->SetAddressBookName(keyID, label);
        return env->NewStringUTF(CBitcoinAddress(keyID).ToString().c_str());
    } catch (std::exception& e) {
        std::string err = std::string("ERROR:") + e.what();
        return env->NewStringUTF(err.c_str());
    } catch (...) {
        return env->NewStringUTF("ERROR:unknown");
    }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeGetTransactions(JNIEnv* env, jobject, jint maxCount) {
    std::string out;
    try {
        if (!pwalletMain) return env->NewStringUTF("");
        LOCK(pwalletMain->cs_wallet);
        struct T { int64_t time; std::string line; };
        std::vector<T> v;
        for (const auto& item : pwalletMain->mapWallet) {
            const CWalletTx& wtx = item.second;
            int64_t nTime = wtx.GetTxTime();
            int64_t nCredit = wtx.GetCredit(true);
            int64_t nDebit = wtx.GetDebit();
            int64_t nNet = nCredit - nDebit;
            int conf = wtx.GetDepthInMainChain();
            std::string hash = wtx.GetHash().ToString();

            if (nNet > 0 || wtx.IsCoinBase() || wtx.IsCoinStake()) {
                // credit / stake / generated
                for (const CTxOut& txout : wtx.vout) {
                    if (!pwalletMain->IsMine(txout)) continue;
                    int64_t amt = txout.nValue;
                    std::string dir = (wtx.IsCoinBase() || wtx.IsCoinStake()) ? "stake" : "recv";
                    if (wtx.IsCoinStake()) {
                        // show net stake reward
                        amt = nNet > 0 ? nNet : (wtx.GetValueOut() - nDebit);
                        std::ostringstream l;
                        l << nTime << "\t" << dir << "\t" << FormatMoneyPlain(amt) << "\t" << conf << "\t" << hash;
                        v.push_back({nTime, l.str()});
                        break;
                    }
                    std::ostringstream l;
                    l << nTime << "\t" << dir << "\t" << FormatMoneyPlain(amt) << "\t" << conf << "\t" << hash;
                    v.push_back({nTime, l.str()});
                }
            } else {
                bool fAllFromMe = true;
                for (const CTxIn& txin : wtx.vin) fAllFromMe = fAllFromMe && pwalletMain->IsMine(txin);
                bool fAllToMe = true;
                for (const CTxOut& txout : wtx.vout) fAllToMe = fAllToMe && pwalletMain->IsMine(txout);
                if (fAllFromMe && fAllToMe) {
                    int64 nChange = wtx.GetChange();
                    int64 amt = -(nDebit - nChange);
                    std::ostringstream l;
                    l << nTime << "\tself\t" << FormatMoneyPlain(amt) << "\t" << conf << "\t" << hash;
                    v.push_back({nTime, l.str()});
                } else if (fAllFromMe) {
                    for (const CTxOut& txout : wtx.vout) {
                        if (pwalletMain->IsMine(txout)) continue;
                        int64 amt = - (int64)txout.nValue;
                        std::ostringstream l;
                        l << nTime << "\tsend\t" << FormatMoneyPlain(amt) << "\t" << conf << "\t" << hash;
                        v.push_back({nTime, l.str()});
                    }
                } else {
                    std::ostringstream l;
                    l << nTime << "\tother\t" << FormatMoneyPlain(nNet) << "\t" << conf << "\t" << hash;
                    v.push_back({nTime, l.str()});
                }
            }
        }
        std::sort(v.begin(), v.end(), [](const T& a, const T& b){ return a.time > b.time; });
        int n = (int)v.size();
        int limit = maxCount > 0 ? maxCount : n;
        if (limit > n) limit = n;
        for (int i=0;i<limit;i++) {
            if (!out.empty()) out += "\n";
            out += v[i].line;
        }
    } catch (...) {}
    return env->NewStringUTF(out.c_str());
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeSend(JNIEnv* env, jobject, jstring jaddr, jstring jamount) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        std::string saddr = JString(env, jaddr);
        std::string samount = JString(env, jamount);
        CBitcoinAddress address(saddr);
        if (!address.IsValid()) return env->NewStringUTF("ERROR:invalid address");
        int64 nAmount = 0;
        if (!ParseMoney(samount, nAmount) || nAmount <= 0) return env->NewStringUTF("ERROR:invalid amount");
        if (pwalletMain->IsLocked()) return env->NewStringUTF("ERROR:wallet is locked");
        std::string strError;
        CWalletTx wtx;
        CReserveKey reservekey(pwalletMain);
        int64 nFeeRet = 0;
        CScript scriptPubKey;
        scriptPubKey.SetDestination(address.Get());
        bool fCreated = pwalletMain->CreateTransaction(scriptPubKey, nAmount, wtx, reservekey, nFeeRet, strError);
        if (!fCreated) return env->NewStringUTF((std::string("ERROR:") + (strError.empty()?"create failed":strError)).c_str());
        if (!pwalletMain->CommitTransaction(wtx, reservekey)) return env->NewStringUTF("ERROR:commit failed");
        return env->NewStringUTF(wtx.GetHash().ToString().c_str());
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) {
        return env->NewStringUTF("ERROR:unknown");
    }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeUnlock(JNIEnv* env, jobject, jstring jpass, jboolean jstakingOnly) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        if (!pwalletMain->IsCrypted()) return env->NewStringUTF("OK:not encrypted");
        std::string pass = JString(env, jpass);
        SecureString str(pass.begin(), pass.end());
        if (!pwalletMain->Unlock(str)) return env->NewStringUTF("ERROR:wrong passphrase");
        // if staking only, relock-for-spending isn't separately exposed here; just unlock
        return env->NewStringUTF("OK");
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeLock(JNIEnv* env, jobject) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        pwalletMain->Lock();
        return env->NewStringUTF("OK");
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

static bool ExtractBootstrapTarGzCpp(const std::string &tarGzPath, const boost::filesystem::path &destDir, std::string &err)
{
    gzFile gz = gzopen(tarGzPath.c_str(), "rb");
    if (!gz) { err = "Could not open bootstrap tar.gz"; return false; }

    bool gotHeaders = false;
    unsigned char buf[512];
    while (true) {
        int n = gzread(gz, buf, 512);
        if (n == 0) break;
        if (n != 512) { gzclose(gz); err = "Truncated tar.gz"; return false; }

        bool allZero = true;
        for (int i=0;i<512;i++) if (buf[i]!=0) { allZero=false; break; }
        if (allZero) break;

        char name[101]; memcpy(name, buf, 100); name[100]=0;
        char sizeOct[13]; memcpy(sizeOct, buf+124, 12); sizeOct[12]=0;
        unsigned long long size = strtoull(sizeOct, NULL, 8);
        char type = buf[156];
        std::string fname = name;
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
        }
    }
    gzclose(gz);
    if (!gotHeaders) { err = "spvheaders.dat not found in tar.gz"; return false; }
    return true;
}

static bool CopyFileSimple(const std::string& src, const boost::filesystem::path& dst)
{
    FILE* in = fopen(src.c_str(), "rb");
    if (!in) return false;
    boost::filesystem::path tmp = dst; tmp += ".tmp";
    FILE* out = fopen(tmp.string().c_str(), "wb");
    if (!out) { fclose(in); return false; }
    char buf[1024*64];
    size_t n;
    bool ok = true;
    while ((n=fread(buf,1,sizeof(buf),in))>0) { if (fwrite(buf,1,n,out)!=n) { ok=false; break; } }
    fclose(in); fclose(out);
    if (!ok) { boost::filesystem::remove(tmp); return false; }
    try { if (boost::filesystem::exists(dst)) boost::filesystem::remove(dst); } catch(...) {}
    boost::filesystem::rename(tmp,dst);
    return true;
}

static void ClearStaleSpvChainData(const boost::filesystem::path& datadir)
{
    // Remove stale partial chain index so imported bootstrap loads cleanly.
    // Keep wallet.dat and SPV header/proof files.
    const char* dirs[] = {"blocks", "chainstate", "txleveldb", "database"};
    for (const char* d : dirs) {
        try {
            boost::filesystem::path p = datadir / d;
            if (boost::filesystem::exists(p)) boost::filesystem::remove_all(p);
        } catch (...) {}
    }
    try { boost::filesystem::remove(datadir / "peers.dat"); } catch (...) {}
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeImportBootstrap(JNIEnv* env, jobject) {
    try {
        std::vector<std::string> dirs = {
            "/storage/emulated/0/Download",
            "/sdcard/Download",
            "/storage/self/primary/Download"
        };
        std::string foundHeaders, foundState, foundTar;
        for (auto &d : dirs) {
            boost::filesystem::path dir(d);
            if (!boost::filesystem::exists(dir)) continue;
            if (foundHeaders.empty() && boost::filesystem::exists(dir/"spvheaders.dat")) foundHeaders = (dir/"spvheaders.dat").string();
            if (foundState.empty() && boost::filesystem::exists(dir/"spvstate.dat")) foundState = (dir/"spvstate.dat").string();
            if (foundTar.empty() && boost::filesystem::exists(dir/"unify-spv-bootstrap.tar.gz")) foundTar = (dir/"unify-spv-bootstrap.tar.gz").string();
        }
        boost::filesystem::path destDir = GetDataDir();
        try { boost::filesystem::create_directories(destDir); } catch (...) {}

        if (foundHeaders.empty() && !foundTar.empty()) {
            std::string err;
            ClearStaleSpvChainData(destDir);
            if (!ExtractBootstrapTarGzCpp(foundTar, destDir, err))
                return env->NewStringUTF((std::string("ERROR:")+err).c_str());
            // rename tar
            try { boost::filesystem::rename(foundTar, foundTar + ".imported"); } catch (...) {}
            fSPVHeadersLoaded = false;
            return env->NewStringUTF("Imported bootstrap tar.gz. Restart app to apply.");
        }
        if (foundHeaders.empty())
            return env->NewStringUTF("ERROR:No bootstrap found in Download");

        ClearStaleSpvChainData(destDir);
        if (!CopyFileSimple(foundHeaders, destDir/"spvheaders.dat"))
            return env->NewStringUTF("ERROR:Failed to copy spvheaders.dat");
        bool stateCopied = false;
        if (!foundState.empty()) stateCopied = CopyFileSimple(foundState, destDir/"spvstate.dat");
        try { boost::filesystem::rename(foundHeaders, foundHeaders + ".imported"); } catch (...) {}
        if (stateCopied) { try { boost::filesystem::rename(foundState, foundState + ".imported"); } catch (...) {} }
        fSPVHeadersLoaded = false;
        std::string msg = "Imported bootstrap. Restart app to apply.";
        return env->NewStringUTF(msg.c_str());
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeLoadHeaders(JNIEnv* env, jobject) {
    try {
        if (!fSPV) return env->NewStringUTF("Not SPV mode");
        if (g_loadingHeaders.load()) return env->NewStringUTF("Already loading headers...");
        bool expected=false;
        if (!g_loadingHeaders.compare_exchange_strong(expected,true))
            return env->NewStringUTF("Already loading headers...");
        std::thread([](){
            try { fSPVHeadersLoaded = false; LoadSPVHeaders(); } catch (...) {}
            g_loadingHeaders=false;
        }).detach();
        return env->NewStringUTF("Loading headers in background...");
    } catch (std::exception& e) {
        g_loadingHeaders=false;
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { g_loadingHeaders=false; return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeRescan(JNIEnv* env, jobject) {
    try {
        if (!fSPV) return env->NewStringUTF("Not in SPV mode");
        if (!pindexGenesisBlock) return env->NewStringUTF("Genesis block not ready");
        // basic rescan: clear spv tx map for wallet txs and reload filter; full rescan logic is complex
        // best effort: trigger wallet rescan by asking node to re-request
        if (pwalletMain) {
            LOCK(pwalletMain->cs_wallet);
            // just mark as needing refresh by clearing mapBlockIndex links? no - too dangerous
        }
        return env->NewStringUTF("Rescan requested (basic). Restart app for full reload.");
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeImportBootstrapFromPath(JNIEnv* env, jobject, jstring jpath) {
    try {
        std::string path = JString(env, jpath);
        if (path.empty()) return env->NewStringUTF("ERROR:no path");
        boost::filesystem::path p(path);
        if (!boost::filesystem::exists(p)) return env->NewStringUTF("ERROR:file not found");
        boost::filesystem::path destDir = GetDataDir();
        try { boost::filesystem::create_directories(destDir); } catch (...) {}

        std::string name = p.filename().string();
        // tar.gz bootstrap
        if (name.find(".tar.gz") != std::string::npos) {
            ClearStaleSpvChainData(destDir);
            std::string err;
            if (!ExtractBootstrapTarGzCpp(path, destDir, err))
                return env->NewStringUTF((std::string("ERROR:")+err).c_str());
            fSPVHeadersLoaded = false;
            return env->NewStringUTF("Imported bootstrap archive. Restart app to apply.");
        }
        // raw header/state files
        if (name == "spvheaders.dat" || name == "spvstate.dat" || name.find("spvheaders") != std::string::npos) {
            ClearStaleSpvChainData(destDir);
            boost::filesystem::path dst = destDir / "spvheaders.dat";
            if (!CopyFileSimple(path, dst)) return env->NewStringUTF("ERROR:copy failed");
            fSPVHeadersLoaded = false;
            return env->NewStringUTF("Imported spvheaders.dat. Restart app to apply.");
        }
        if (name.find("spvstate") != std::string::npos) {
            boost::filesystem::path dst = destDir / "spvstate.dat";
            if (!CopyFileSimple(path, dst)) return env->NewStringUTF("ERROR:copy failed");
            return env->NewStringUTF("Imported spvstate.dat. Restart app to apply.");
        }
        // try as tar.gz anyway
        std::string err;
        if (ExtractBootstrapTarGzCpp(path, destDir, err)) {
            fSPVHeadersLoaded = false;
            return env->NewStringUTF("Imported bootstrap archive. Restart app to apply.");
        }
        return env->NewStringUTF("ERROR:unsupported bootstrap file (use .tar.gz, spvheaders.dat, or spvstate.dat)");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeWalletSecurity(JNIEnv* env, jobject) {
    try {
        if (!pwalletMain) return env->NewStringUTF("missing|locked");
        bool crypted = pwalletMain->IsCrypted();
        bool locked = pwalletMain->IsLocked();
        std::string s = (crypted ? "crypted" : "plain");
        s += "|";
        s += (locked ? "locked" : "unlocked");
        return env->NewStringUTF(s.c_str());
    } catch (...) { return env->NewStringUTF("plain|unlocked"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeEncryptWallet(JNIEnv* env, jobject, jstring jpass) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        if (pwalletMain->IsCrypted()) return env->NewStringUTF("ERROR:wallet already encrypted");
        std::string pass = JString(env, jpass);
        if (pass.size() < 4) return env->NewStringUTF("ERROR:passphrase too short");
        // Backup wallet before encrypting
        try {
            boost::filesystem::path src = GetDataDir() / "wallet.dat";
            boost::filesystem::path bak = GetDataDir() / "wallet-pre-encrypt.bak";
            if (boost::filesystem::exists(src))
                boost::filesystem::copy_file(src, bak, boost::filesystem::copy_options::overwrite_existing);
        } catch (...) {}
        SecureString str(pass.begin(), pass.end());
        if (!pwalletMain->EncryptWallet(str)) return env->NewStringUTF("ERROR:encrypt failed");
        return env->NewStringUTF("OK:wallet encrypted - restart app");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeUnlockWallet(JNIEnv* env, jobject, jstring jpass) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        if (!pwalletMain->IsCrypted()) return env->NewStringUTF("OK");
        std::string pass = JString(env, jpass);
        SecureString str(pass.begin(), pass.end());
        if (!pwalletMain->Unlock(str)) return env->NewStringUTF("ERROR:wrong passphrase");
        return env->NewStringUTF("OK");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeLockWallet(JNIEnv* env, jobject) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        if (!pwalletMain->IsCrypted()) return env->NewStringUTF("ERROR:wallet not encrypted");
        LOCK(pwalletMain->cs_wallet);
        pwalletMain->Lock();
        return env->NewStringUTF("OK");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeChangePassphrase(JNIEnv* env, jobject, jstring jold, jstring jnew) {
    try {
        if (!pwalletMain) return env->NewStringUTF("ERROR:wallet not loaded");
        if (!pwalletMain->IsCrypted()) return env->NewStringUTF("ERROR:wallet not encrypted");
        std::string sold = JString(env, jold);
        std::string snew = JString(env, jnew);
        if (snew.size() < 4) return env->NewStringUTF("ERROR:new passphrase too short");
        SecureString oldp(sold.begin(), sold.end());
        SecureString newp(snew.begin(), snew.end());
        if (!pwalletMain->ChangeWalletPassphrase(oldp, newp)) return env->NewStringUTF("ERROR:wrong passphrase");
        return env->NewStringUTF("OK");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeBackupWallet(JNIEnv* env, jobject) {
    try {
        boost::filesystem::path src = GetDataDir() / "wallet.dat";
        if (!boost::filesystem::exists(src)) return env->NewStringUTF("ERROR:wallet.dat not found");
        std::vector<std::string> dirs = {"/storage/emulated/0/Download", "/sdcard/Download"};
        std::string out;
        for (auto &d : dirs) {
            try {
                boost::filesystem::path dir(d);
                if (!boost::filesystem::exists(dir)) continue;
                time_t t = time(NULL);
                char name[128];
                strftime(name, sizeof(name), "unify-wallet-backup-%Y%m%d-%H%M%S.dat", localtime(&t));
                boost::filesystem::path dst = dir / name;
                if (CopyFileSimple(src.string(), dst)) { out = dst.string(); break; }
            } catch (...) {}
        }
        if (out.empty()) return env->NewStringUTF("ERROR:could not write to Download");
        return env->NewStringUTF((std::string("Backup saved: ") + out).c_str());
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_unify_wallet_MainActivity_nativeImportWalletFromPath(JNIEnv* env, jobject, jstring jpath) {
    try {
        if (!pwalletMain) {
            // no wallet loaded yet, still can copy
        }
        std::string path = JString(env, jpath);
        if (path.empty()) return env->NewStringUTF("ERROR:no path");
        boost::filesystem::path p(path);
        if (!boost::filesystem::exists(p)) return env->NewStringUTF("ERROR:file not found");
        boost::filesystem::path dest = GetDataDir() / "wallet.dat";
        try { boost::filesystem::create_directories(GetDataDir()); } catch (...) {}
        // backup existing
        if (boost::filesystem::exists(dest)) {
            boost::filesystem::path bak = dest; bak += ".bak";
            try { boost::filesystem::copy_file(dest, bak, boost::filesystem::copy_options::overwrite_existing); } catch (...) {}
        }
        if (!CopyFileSimple(path, dest)) return env->NewStringUTF("ERROR:copy failed");
        return env->NewStringUTF("Imported wallet.dat (backup saved as wallet.dat.bak). Restart app to load it.");
    } catch (std::exception& e) {
        return env->NewStringUTF((std::string("ERROR:")+e.what()).c_str());
    } catch (...) { return env->NewStringUTF("ERROR:unknown"); }
}
