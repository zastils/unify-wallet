#!/usr/bin/env bash
set -euo pipefail
# Verify an old-UNIFY ownership claim message signature using an old UNIFY node RPC.
# Usage:
#   RPC_USER=... RPC_PASS=... RPC_PORT=18649 ./verify_claim.sh "<old_address>" "<signature>" "<new_unify_address>" "<yyyy-mm-dd>"
#
# Never ask users for private keys/wallet.dat/seed.

OLD_ADDR=${1:?old_address}
SIG=${2:?signature}
NEW_ADDR=${3:?new_unify_address}
DATE=${4:?yyyy-mm-dd}
RPC_HOST=${RPC_HOST:-127.0.0.1}
RPC_PORT=${RPC_PORT:-18649}
RPC_USER=${RPC_USER:?RPC_USER required}
RPC_PASS=${RPC_PASS:?RPC_PASS required}

MESSAGE="UNIFY-NEW-CLAIM ${NEW_ADDR} ${DATE}"

echo "Message: $MESSAGE"
echo "Old address: $OLD_ADDR"
echo "New address: $NEW_ADDR"
echo

# JSON-RPC verifymessage
BODY=$(python3 - <<PY
import json
print(json.dumps({"jsonrpc":"1.0","id":"verify","method":"verifymessage","params":["$OLD_ADDR","$SIG","$MESSAGE"]}))
PY
)

RESP=$(curl -s --user "$RPC_USER:$RPC_PASS" --data-binary "$BODY" -H 'content-type: text/plain;' "http://$RPC_HOST:$RPC_PORT/")
echo "RPC response: $RESP"

python3 - <<PY
import json,sys
r=json.loads('''$RESP''')
ok = r.get('result') is True
print('VERIFIED' if ok else 'NOT VERIFIED')
sys.exit(0 if ok else 2)
PY
