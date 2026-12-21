// Qt6/QML entrypoint for the Unify wallet.
// Boots the same core as bitcoin.cpp, then shows a QML UI instead of the
// legacy Qt Widgets main window. Consensus/wallet/network code is unchanged.

#include <QApplication>
#include <QFontDatabase>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QSortFilterProxyModel>


#include <QMessageBox>
#include <QTimer>
#include <QTranslator>
#include <QLibraryInfo>
#include <QThread>
#ifdef Q_OS_ANDROID
#include <QtCore/qnativeinterface.h>
#endif

#include "guiutil.h"
#include "clientmodel.h"
#include "walletmodel.h"
#include "optionsmodel.h"
#include "transactiontablemodel.h"
#include "addresstablemodel.h"
#include "guiutil.h"
#include "guiconstants.h"
#include "init.h"
#include "util.h"
#include "ui_interface.h"
#include "paymentserver.h"
#include "splashscreen.h"
#include "qmlbridge.h"

class RecentTxProxy : public QSortFilterProxyModel {
public:
    explicit RecentTxProxy(QObject* parent=nullptr):QSortFilterProxyModel(parent){ setDynamicSortFilter(true); }
protected:
    bool filterAcceptsRow(int source_row, const QModelIndex&) const override { return source_row < 3; }
};

#include <stdint.h>

Q_DECLARE_METATYPE(bool*)

static SplashScreen *splashref = 0;

static bool ThreadSafeMessageBox(const std::string& message, const std::string& caption, unsigned int style)
{
    (void)style;
    printf("%s: %s\n", caption.c_str(), message.c_str());
    fprintf(stderr, "%s: %s\n", caption.c_str(), message.c_str());
    return false;
}

static bool ThreadSafeAskFee(int64 nFeeRequired)
{
    // In QML mode, fall back to allowing the default fee behavior.
    (void)nFeeRequired;
    return true;
}

static void InitMessage(const std::string &message)
{
    if(splashref)
    {
        splashref->showMessage(QString::fromStdString(message), Qt::AlignBottom|Qt::AlignHCenter, QColor(255,255,255));
        qApp->processEvents();
    }
    printf("init message: %s\n", message.c_str());
}

static std::string Translate(const char* psz)
{
    return QCoreApplication::translate("bitcoin-core", psz).toStdString();
}

static void handleRunawayException(std::exception *e)
{
    PrintExceptionContinue(e, "Runaway exception");
    QMessageBox::critical(0, "Runaway exception", QObject::tr("A fatal error occurred. Unify can no longer continue safely and will quit.") + QString("\n\n") + QString::fromStdString(strMiscWarning));
    exit(1);
}

#ifndef BITCOIN_QT_TEST
int main(int argc, char *argv[])
{
    ParseParameters(argc, argv);

#if QT_VERSION < 0x050000
    QTextCodec::setCodecForTr(QTextCodec::codecForName("UTF-8"));
    QTextCodec::setCodecForCStrings(QTextCodec::codecForTr());
#endif

    Q_INIT_RESOURCE(bitcoin);
    Q_INIT_RESOURCE(qml);

    QApplication app(argc, argv);

    QFontDatabase::addApplicationFont(":/fonts/NotoSans-Regular.ttf");
    QFontDatabase::addApplicationFont(":/fonts/NotoSans-Bold.ttf");

    qRegisterMetaType< bool* >();

    if (PaymentServer::ipcSendCommandLine())
        exit(0);
    PaymentServer* paymentServer = new PaymentServer(&app);

    app.installEventFilter(new GUIUtil::ToolTipToRichTextFilter(TOOLTIP_WRAP_THRESHOLD, &app));

    if (!boost::filesystem::is_directory(GetDataDir(false)))
    {
        QMessageBox::critical(0, "Unify",
                              QString("Error: Specified data directory \"%1\" does not exist.").arg(QString::fromStdString(mapArgs["-datadir"])));
        return 1;
    }
    ReadConfigFile(mapArgs, mapMultiArgs);

    QApplication::setOrganizationName("Unify");
    QApplication::setOrganizationDomain("unify.org");
    if(GetBoolArg("-testnet"))
        QApplication::setApplicationName("Unify-Qt-testnet");
    else
        QApplication::setApplicationName("Unify-Qt");

    OptionsModel optionsModel;

    QString lang_territory = QString::fromStdString(GetArg("-lang", QLocale::system().name().toStdString()));
    QString lang = lang_territory;
    lang.truncate(lang_territory.lastIndexOf('_'));

    QTranslator qtTranslatorBase, qtTranslator, translatorBase, translator;
    if (qtTranslatorBase.load("qt_" + lang, QLibraryInfo::location(QLibraryInfo::TranslationsPath)))
        app.installTranslator(&qtTranslatorBase);
    if (qtTranslator.load("qt_" + lang_territory, QLibraryInfo::location(QLibraryInfo::TranslationsPath)))
        app.installTranslator(&qtTranslator);
    if (translatorBase.load(lang, ":/translations/"))
        app.installTranslator(&translatorBase);
    if (translator.load(lang_territory, ":/translations/"))
        app.installTranslator(&translator);

    uiInterface.ThreadSafeMessageBox.connect(ThreadSafeMessageBox);
    uiInterface.ThreadSafeAskFee.connect(ThreadSafeAskFee);
    uiInterface.InitMessage.connect(InitMessage);
    uiInterface.Translate.connect(Translate);

    if (mapArgs.count("-?") || mapArgs.count("--help"))
    {
        // HelpMessageBox lives in GUIUtil in the full widget build; keep simple here.
        printf("Unify Qt (QML)\n");
        return 1;
    }

    SplashScreen splash(QPixmap(), Qt::WindowFlags(0));
    if (GetBoolArg("-splash", true) && !GetBoolArg("-min"))
    {
        splash.show();
        splash.setAutoFillBackground(true);
        splashref = &splash;
    }

    app.processEvents();
    app.setQuitOnLastWindowClosed(false);

    try
    {
        boost::thread_group threadGroup;

        QTimer pollShutdownTimer;
        QObject::connect(&pollShutdownTimer, &QTimer::timeout, [](){
            if (ShutdownRequested()) QCoreApplication::quit();
        });
        pollShutdownTimer.start(200);

        if(AppInit2(threadGroup))
        {
            {
                optionsModel.Upgrade();

                ClientModel clientModel(&optionsModel);
                WalletModel *walletModel = 0;
                if(pwalletMain)
                    walletModel = new WalletModel(pwalletMain, &optionsModel);

                QmlWalletBridge walletBridge;
                QmlClientBridge clientBridge;
                clientBridge.setClientModel(&clientModel);
                if (walletModel) walletBridge.setWalletModel(walletModel);

                ReceiveAddressFilterProxy receiveProxy;
                if (walletModel && walletModel->getAddressTableModel()) {
                    receiveProxy.setSourceModel(walletModel->getAddressTableModel());
                    receiveProxy.setFilterRole(AddressTableModel::TypeRole);
                    receiveProxy.setFilterFixedString(AddressTableModel::Receive);
                }

                QQmlApplicationEngine engine;
                engine.rootContext()->setContextProperty("wallet", &walletBridge);
                engine.rootContext()->setContextProperty("client", &clientBridge);
                QAbstractItemModel* txSrc = walletModel ? (QAbstractItemModel*)walletModel->getTransactionTableModel() : nullptr;
                QObject* txModel = nullptr;
                QSortFilterProxyModel* recentModel = nullptr;
                if (txSrc) {
                    TxSortProxy* sortProxy = new TxSortProxy(&engine);
                    sortProxy->setSourceModel(txSrc);
                    sortProxy->setSortRole(Qt::EditRole);
                    sortProxy->sort(TransactionTableModel::Date, Qt::AscendingOrder);

                    TxLimitProxy* p = new TxLimitProxy(&engine);
                    p->setSourceModel(sortProxy);
                    walletBridge.setTxProxy(p);
                    txModel = p;

                    RecentTxProxy* r = new RecentTxProxy(&engine);
                    r->setSourceModel(sortProxy);
                    recentModel = r;
                }
                engine.rootContext()->setContextProperty("transactions", txModel);
                engine.rootContext()->setContextProperty("recentTransactions", recentModel);
                engine.rootContext()->setContextProperty("addresses", &receiveProxy);
                engine.rootContext()->setContextProperty("walletModel", walletModel ? (QObject*)walletModel : (QObject*)nullptr);

                const QUrl url(QStringLiteral("qrc:/qml/Main.qml"));
                QObject::connect(&engine, &QQmlApplicationEngine::objectCreated,
                                 &app, [url](QObject *obj, const QUrl &objUrl) {
                    if (!obj && url == objUrl) QCoreApplication::exit(-1);
                }, Qt::QueuedConnection);
#ifdef Q_OS_ANDROID
                auto hideSplash = []() {
                    QNativeInterface::QAndroidApplication::runOnAndroidMainThread([]() {
                        QNativeInterface::QAndroidApplication::hideSplashScreen();
                    });
                };
                hideSplash();
                QTimer::singleShot(0, hideSplash);
                QTimer::singleShot(100, hideSplash);
                QTimer::singleShot(500, hideSplash);
                QTimer::singleShot(2000, hideSplash);
                QTimer::singleShot(5000, hideSplash);
#endif
                engine.load(url);
#ifdef Q_OS_ANDROID
                hideSplash();
                QTimer::singleShot(100, hideSplash);
                QTimer::singleShot(500, hideSplash);
                QTimer::singleShot(2000, hideSplash);
                QTimer::singleShot(5000, hideSplash);
#endif

                if (splashref) {
                    splash.finish(nullptr);
                    splashref = 0;
                }

                app.exec();

                engine.deleteLater();
                delete walletModel;
            }
            threadGroup.interrupt_all();
            threadGroup.join_all();
            Shutdown();
        }
        else
        {
            threadGroup.interrupt_all();
            threadGroup.join_all();
            Shutdown();
            return 1;
        }
    } catch (std::exception& e) {
        handleRunawayException(&e);
    } catch (...) {
        handleRunawayException(NULL);
    }
    return 0;
}
#endif
