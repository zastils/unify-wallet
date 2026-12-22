cmake_minimum_required(VERSION 3.22)
project(unify_core LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
# Unify source requires assertions enabled
add_compile_options(-UNDEBUG)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Paths
set(UNIFY_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../../../..")
set(SRC "${UNIFY_ROOT}/cpp-source/src")
set(DEPS "${UNIFY_ROOT}/android/deps")

set(Boost_INCLUDE_DIR "${DEPS}/boost/include")
set(OPENSSL_INCLUDE_DIR "${DEPS}/openssl/include")
set(OPENSSL_CRYPTO_LIBRARY "${DEPS}/openssl/lib/libcrypto.a")
set(OPENSSL_SSL_LIBRARY "${DEPS}/openssl/lib/libssl.a")
set(BDB_INCLUDE_DIR "${DEPS}/bdb/include")
set(BDB_LIBRARY "${DEPS}/bdb/lib/libdb_cxx.a")
set(LEVELDB_LIBRARY "${DEPS}/leveldb/libleveldb.a")
set(MEMENV_LIBRARY "${DEPS}/leveldb/libmemenv.a")

# Boost libs (prebuilt static) - link directly
set(BOOST_LIB_DIR "${DEPS}/boost/lib")

set(CORE_SOURCES
    ${SRC}/alert.cpp
    ${SRC}/version.cpp
    ${SRC}/sync.cpp
    ${SRC}/util.cpp
    ${SRC}/hash.cpp
    ${SRC}/netbase.cpp
    ${SRC}/key.cpp
    ${SRC}/script.cpp
    ${SRC}/main.cpp
    ${SRC}/miner.cpp
    ${SRC}/init.cpp
    ${SRC}/net.cpp
    ${SRC}/bloom.cpp
    ${SRC}/checkpoints.cpp
    ${SRC}/addrman.cpp
    ${SRC}/db.cpp
    ${SRC}/walletdb.cpp
    ${SRC}/wallet.cpp
    ${SRC}/keystore.cpp
    ${SRC}/bitcoinrpc.cpp
    ${SRC}/rpcdump.cpp
    ${SRC}/rpcnet.cpp
    ${SRC}/rpcmining.cpp
    ${SRC}/rpcwallet.cpp
    ${SRC}/rpcblockchain.cpp
    ${SRC}/rpcrawtransaction.cpp
    ${SRC}/crypter.cpp
    ${SRC}/protocol.cpp
    ${SRC}/scrypt.cpp
    ${SRC}/noui.cpp
    ${SRC}/kernel.cpp
    ${SRC}/leveldb.cpp
    ${SRC}/txdb.cpp
    ${SRC}/txdb-leveldb.cpp
)

add_library(unify_core SHARED
    native-lib.cpp
    ${CORE_SOURCES}
)

target_include_directories(unify_core PRIVATE
    ${SRC} ${SRC}/json ${SRC}/leveldb/include ${SRC}/leveldb/helpers
    ${BDB_INCLUDE_DIR}
    ${OPENSSL_INCLUDE_DIR}
    ${Boost_INCLUDE_DIR}
)

target_compile_definitions(unify_core PRIVATE
    BOOST_THREAD_USE_LIB BOOST_SPIRIT_THREADSAFE
    __STDC_FORMAT_MACROS
)

# Find boost static libs
file(GLOB BOOST_LIBS "${BOOST_LIB_DIR}/libboost_*.a")

find_library(log-lib log)
find_library(zlib-lib z)

target_link_libraries(unify_core PRIVATE
    ${BOOST_LIBS}
    ${OPENSSL_SSL_LIBRARY}
    ${OPENSSL_CRYPTO_LIBRARY}
    ${BDB_LIBRARY}
    ${LEVELDB_LIBRARY}
    ${MEMENV_LIBRARY}
    ${zlib-lib}
    ${log-lib}
)
