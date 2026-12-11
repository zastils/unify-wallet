# Windows (MinGW-w64) cross-build for the Qt wallet. See README-WINDOWS.md.
# The wallet/chain core is unchanged from the original Unify v1.3.0.5 code;
# this build simply compiles it with Qt6 + OpenSSL 3 (see src/bignum.h,
# src/key.cpp, src/crypter.cpp port notes in the repo README).
cmake_minimum_required(VERSION 3.16)
project(unify-qt-win CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTOUIC OFF)  # explicit qt6_wrap_ui below (ui_interface.h false positive)
set(CMAKE_AUTORCC ON)

# Cross-compiling from Linux: host Qt6 tools (moc/uic/rcc, ELF) must be used
# instead of the Windows .exe tools shipped in the target Qt.
set(QT_MOC_EXECUTABLE "/usr/lib/qt6/libexec/moc" CACHE FILEPATH "" FORCE)
set(QT_RCC_EXECUTABLE "/usr/lib/qt6/libexec/rcc" CACHE FILEPATH "" FORCE)
set(QT_UIC_EXECUTABLE "/usr/lib/qt6/libexec/uic" CACHE FILEPATH "" FORCE)
set(CMAKE_SYSTEM_IGNORE_PATH "/usr/include")  # keep host headers out of the MinGW build
find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets Network)
# Qt6Gui (built for MinGW) found the HOST Vulkan headers in /usr/include;
# that -isystem entry would shadow the MinGW C headers. Drop it.
get_target_property(_qt_gui_includes Qt6::Gui INTERFACE_INCLUDE_DIRECTORIES)
if(_qt_gui_includes)
  list(REMOVE_ITEM _qt_gui_includes /usr/include)
  set_target_properties(Qt6::Gui PROPERTIES INTERFACE_INCLUDE_DIRECTORIES "${_qt_gui_includes}")
endif()
# Imported tool targets still point at the Windows .exe tools; retarget them.
foreach(_qttool moc uic rcc)
  if(TARGET Qt6::${_qttool})
    set_target_properties(Qt6::${_qttool} PROPERTIES
      IMPORTED_LOCATION "/usr/lib/qt6/libexec/${_qttool}")
  endif()
endforeach()

# Deps prefix built for MinGW (Boost static, OpenSSL static, Berkeley DB 5.3)
set(DEPS_WIN /opt/deps-win CACHE PATH "MinGW deps prefix (openssl + db_cxx)")
set(BOOST_WIN /tmp/boost_1_86_0 CACHE PATH "Boost source/build tree (MinGW)")

# Translations: the .qrc embeds locale/*.qm next to the .ts sources.
# Generate them at configure time with the host lrelease (the .pro build
# did the same via system(lrelease ...)). Fresh clones have no .qm files.
file(GLOB _unify_ts ${CMAKE_SOURCE_DIR}/src/qt/locale/bitcoin_*.ts)
foreach(_ts ${_unify_ts})
  get_filename_component(_tsbase ${_ts} NAME_WE)
  execute_process(
    COMMAND /usr/lib/qt6/bin/lrelease -silent ${_ts} -qm ${CMAKE_SOURCE_DIR}/src/qt/locale/${_tsbase}.qm
    RESULT_VARIABLE _lrelease_rc)
  if(NOT _lrelease_rc EQUAL 0)
    message(WARNING "lrelease failed for ${_ts} (rc=${_lrelease_rc}); translations may be missing")
  endif()
endforeach()

add_custom_command(
  OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/build/build.h
  COMMAND ${CMAKE_COMMAND} -E make_directory ${CMAKE_CURRENT_BINARY_DIR}/build
  COMMAND /bin/sh ${CMAKE_SOURCE_DIR}/share/genbuild.sh ${CMAKE_CURRENT_BINARY_DIR}/build/build.h
  WORKING_DIRECTORY ${CMAKE_SOURCE_DIR}
  DEPENDS ${CMAKE_SOURCE_DIR}/share/genbuild.sh)

# wallet.h includes the real header "ui_interface.h", which AUTOUIC would
# mistake for a generated ui_*.h file. Core headers have no .ui forms.
file(GLOB _core_hdrs RELATIVE ${CMAKE_SOURCE_DIR} src/*.h src/*.cpp src/json/*.h src/json/*.cpp)
set_source_files_properties(${_core_hdrs} PROPERTIES SKIP_AUTOUIC ON)

add_executable(unify-qt64 WIN32
    src/qt/bitcoin.cpp
    src/qt/bitcoingui.cpp
    src/qt/transactiontablemodel.cpp
    src/qt/addresstablemodel.cpp
    src/qt/optionsdialog.cpp
    src/qt/sendcoinsdialog.cpp
    src/qt/coincontroldialog.cpp
    src/qt/coincontroltreewidget.cpp
    src/qt/addressbookpage.cpp
    src/qt/signverifymessagedialog.cpp
    src/qt/aboutdialog.cpp
    src/qt/editaddressdialog.cpp
    src/qt/bitcoinaddressvalidator.cpp
    src/alert.cpp
    src/version.cpp
    src/sync.cpp
    src/util.cpp
    src/hash.cpp
    src/netbase.cpp
    src/key.cpp
    src/script.cpp
    src/main.cpp
    src/miner.cpp
    src/init.cpp
    src/net.cpp
    src/bloom.cpp
    src/checkpoints.cpp
    src/addrman.cpp
    src/db.cpp
    src/walletdb.cpp
    src/qt/clientmodel.cpp
    src/qt/guiutil.cpp
    src/qt/transactionrecord.cpp
    src/qt/optionsmodel.cpp
    src/qt/monitoreddatamapper.cpp
    src/qt/transactiondesc.cpp
    src/qt/transactiondescdialog.cpp
    src/qt/bitcoinstrings.cpp
    src/qt/bitcoinamountfield.cpp
    src/wallet.cpp
    src/keystore.cpp
    src/qt/transactionfilterproxy.cpp
    src/qt/transactionview.cpp
    src/qt/walletmodel.cpp
    src/qt/walletview.cpp
    src/qt/walletstack.cpp
    src/qt/walletframe.cpp
    src/bitcoinrpc.cpp
    src/rpcdump.cpp
    src/rpcnet.cpp
    src/rpcmining.cpp
    src/rpcwallet.cpp
    src/rpcblockchain.cpp
    src/rpcrawtransaction.cpp
    src/qt/overviewpage.cpp
    src/qt/csvmodelwriter.cpp
    src/crypter.cpp
    src/qt/sendcoinsentry.cpp
    src/qt/qvalidatedlineedit.cpp
    src/qt/bitcoinunits.cpp
    src/qt/qvaluecombobox.cpp
    src/qt/askpassphrasedialog.cpp
    src/protocol.cpp
    src/qt/notificator.cpp
    src/qt/paymentserver.cpp
    src/qt/rpcconsole.cpp
    src/scrypt.cpp
    src/noui.cpp
    src/kernel.cpp
    src/leveldb.cpp
    src/txdb.cpp
    src/qt/splashscreen.cpp
    src/txdb-leveldb.cpp
    src/scrypt-sse2.cpp
    src/qt/bitcoin.qrc
    ${CMAKE_CURRENT_BINARY_DIR}/build/build.h
)
set_source_files_properties(src/scrypt-sse2.cpp PROPERTIES COMPILE_OPTIONS "-msse2")
qt6_wrap_ui(UIC_HEADERS
    src/qt/forms/sendcoinsdialog.ui
    src/qt/forms/coincontroldialog.ui
    src/qt/forms/addressbookpage.ui
    src/qt/forms/signverifymessagedialog.ui
    src/qt/forms/aboutdialog.ui
    src/qt/forms/editaddressdialog.ui
    src/qt/forms/transactiondescdialog.ui
    src/qt/forms/overviewpage.ui
    src/qt/forms/sendcoinsentry.ui
    src/qt/forms/askpassphrasedialog.ui
    src/qt/forms/rpcconsole.ui
    src/qt/forms/optionsdialog.ui
)
target_sources(unify-qt64 PRIVATE ${UIC_HEADERS})
# Headers listed so AUTOMOC picks up Q_OBJECT classes reliably.
target_sources(unify-qt64 PRIVATE
    src/qt/bitcoingui.h
    src/qt/transactiontablemodel.h
    src/qt/addresstablemodel.h
    src/qt/optionsdialog.h
    src/qt/sendcoinsdialog.h
    src/qt/coincontroldialog.h
    src/qt/coincontroltreewidget.h
    src/qt/addressbookpage.h
    src/qt/signverifymessagedialog.h
    src/qt/aboutdialog.h
    src/qt/editaddressdialog.h
    src/qt/bitcoinaddressvalidator.h
    src/alert.h
    src/addrman.h
    src/base58.h
    src/bignum.h
    src/checkpoints.h
    src/coincontrol.h
    src/compat.h
    src/sync.h
    src/util.h
    src/hash.h
    src/uint256.h
    src/kernel.h
    src/serialize.h
    src/main.h
    src/miner.h
    src/net.h
    src/key.h
    src/db.h
    src/txdb.h
    src/walletdb.h
    src/script.h
    src/init.h
    src/bloom.h
    src/mruset.h
    src/checkqueue.h
    src/json/json_spirit_writer_template.h
    src/json/json_spirit_writer.h
    src/json/json_spirit_value.h
    src/json/json_spirit_utils.h
    src/json/json_spirit_stream_reader.h
    src/json/json_spirit_reader_template.h
    src/json/json_spirit_reader.h
    src/json/json_spirit_error_position.h
    src/json/json_spirit.h
    src/qt/clientmodel.h
    src/qt/guiutil.h
    src/qt/transactionrecord.h
    src/qt/guiconstants.h
    src/qt/optionsmodel.h
    src/qt/monitoreddatamapper.h
    src/qt/transactiondesc.h
    src/qt/transactiondescdialog.h
    src/qt/bitcoinamountfield.h
    src/wallet.h
    src/keystore.h
    src/qt/transactionfilterproxy.h
    src/qt/transactionview.h
    src/qt/walletmodel.h
    src/qt/walletview.h
    src/qt/walletstack.h
    src/qt/walletframe.h
    src/bitcoinrpc.h
    src/qt/overviewpage.h
    src/qt/csvmodelwriter.h
    src/crypter.h
    src/qt/sendcoinsentry.h
    src/qt/qvalidatedlineedit.h
    src/qt/bitcoinunits.h
    src/qt/qvaluecombobox.h
    src/qt/askpassphrasedialog.h
    src/protocol.h
    src/qt/notificator.h
    src/qt/paymentserver.h
    src/allocators.h
    src/ui_interface.h
    src/qt/rpcconsole.h
    src/scrypt.h
    src/version.h
    src/netbase.h
    src/clientversion.h
    src/txdb.h
    src/leveldb.h
    src/threadsafety.h
    src/limitedmap.h
    src/qt/splashscreen.h
)

target_include_directories(unify-qt64 BEFORE PRIVATE /usr/x86_64-w64-mingw32/include)
target_include_directories(unify-qt64 PRIVATE
  src src/json src/qt
  src/leveldb/include src/leveldb/helpers
  ${CMAKE_CURRENT_BINARY_DIR}/build
  ${CMAKE_CURRENT_BINARY_DIR}
  ${DEPS_WIN}/include
  ${BOOST_WIN}
)
target_compile_definitions(unify-qt64 PRIVATE
  QT_GUI BOOST_THREAD_USE_LIB BOOST_SPIRIT_THREADSAFE
  USE_IPV6=1 USE_SSE2 WIN32 _MT
)
target_link_libraries(unify-qt64 PRIVATE
  Qt6::Core Qt6::Gui Qt6::Widgets Qt6::Network
  ${CMAKE_SOURCE_DIR}/src/leveldb/libleveldb.a
  ${CMAKE_SOURCE_DIR}/src/leveldb/libmemenv.a
  ${BOOST_WIN}/stage/lib/libboost_system.a
  ${BOOST_WIN}/stage/lib/libboost_filesystem.a
  ${BOOST_WIN}/stage/lib/libboost_program_options.a
  ${BOOST_WIN}/stage/lib/libboost_thread.a
  ${BOOST_WIN}/stage/lib/libboost_chrono.a
  ${BOOST_WIN}/stage/lib/libboost_atomic.a
  ${DEPS_WIN}/lib64/libssl.a
  ${DEPS_WIN}/lib64/libcrypto.a
  ${DEPS_WIN}/lib/libdb_cxx.a
  ws2_32 shlwapi mswsock ole32 oleaut32 uuid gdi32 crypt32 bcrypt advapi32
)
target_link_options(unify-qt64 PRIVATE -static-libgcc -static-libstdc++ -mwindows)
set_target_properties(unify-qt64 PROPERTIES OUTPUT_NAME "unify-qt")
