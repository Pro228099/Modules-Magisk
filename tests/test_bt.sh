#!/bin/sh
# Тесты btctl: конфиг, установка свойств AVRCP, boot-режим без setprop.
set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/bin/btctl
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

BIN=$TMP/bin
PROPS=$TMP/props
SETLOG=$TMP/setprop.log
SVCLOG=$TMP/svc.log
mkdir -p "$BIN" "$PROPS"

cat >"$BIN/resetprop" <<'EOF'
#!/bin/sh
[ "$1" = "-n" ] && shift
printf '%s' "$2" >"$BT_TEST_PROPS/$1"
EOF
cat >"$BIN/getprop" <<'EOF'
#!/bin/sh
cat "$BT_TEST_PROPS/$1" 2>/dev/null
EOF
cat >"$BIN/setprop" <<'EOF'
#!/bin/sh
printf '%s=%s\n' "$1" "$2" >>"$BT_TEST_SETLOG"
EOF
cat >"$BIN/settings" <<'EOF'
#!/bin/sh
printf '%s\n' "${BT_TEST_BT_ON:-1}"
EOF
cat >"$BIN/svc" <<'EOF'
#!/bin/sh
printf 'svc %s\n' "$*" >>"$BT_TEST_SVCLOG"
EOF
cat >"$BIN/cmd" <<'EOF'
#!/bin/sh
printf 'cmd %s\n' "$*" >>"$BT_TEST_SVCLOG"
EOF
chmod +x "$BIN"/*

PYTHON=$(command -v python3 2>/dev/null || true)
export PATH=/usr/bin:/bin
export BT_TEST_PROPS="$PROPS"
export BT_TEST_SETLOG="$SETLOG"
export BT_TEST_SVCLOG="$SVCLOG"
export BT_TEST_BT_ON=1
export BT_DATA_DIR="$TMP/data"
export BT_CONF="$TMP/data/bt.conf"
export BT_LOG="$TMP/data/bt.log"
export BT_RESETPROP_BIN="$BIN/resetprop"
export BT_SETPROP_BIN="$BIN/setprop"
export BT_GETPROP_BIN="$BIN/getprop"
export BT_SETTINGS_BIN="$BIN/settings"
export BT_SVC_BIN="$BIN/svc"
export BT_CMD_BIN="$BIN/cmd"
export BT_SKIP_RESTART=1

pass=0
fail=0
check() {
  desc=$1
  expected=$2
  actual=$3
  if [ "$actual" = "$expected" ]; then
    pass=$((pass + 1))
    printf 'PASS %s\n' "$desc"
  else
    fail=$((fail + 1))
    printf 'FAIL %s: expected [%s], got [%s]\n' "$desc" "$expected" "$actual"
  fi
}
get() {
  sh "$CTL" status 2>/dev/null | sed -n "s/^$1=//p"
}
prop() {
  cat "$PROPS/$1" 2>/dev/null
}

# Defaults: disabled, applied (nothing to change).
check 'default enabled' false "$(get enabled)"
check 'default auto_start' true "$(get auto_start)"
check 'default applied' 1 "$(get applied)"

# Enable: writes both props to false.
check 'enable ok' ok "$(sh "$CTL" enable)"
check 'enable enabled' true "$(get enabled)"
check 'enable prop' false "$(prop bluetooth.profile.avrcp.target.enabled)"
check 'enable new prop' false "$(prop persist.bluetooth.enablenewavrcp)"
check 'enable applied' 1 "$(get applied)"

# Auto-start toggle persists.
check 'set auto_start ok' ok "$(sh "$CTL" set AUTO_START false)"
check 'auto_start false' false "$(get auto_start)"

# Disable: props back to true.
check 'disable ok' ok "$(sh "$CTL" disable)"
check 'disable enabled' false "$(get enabled)"
check 'disable prop' true "$(prop bluetooth.profile.avrcp.target.enabled)"
check 'disable new prop' true "$(prop persist.bluetooth.enablenewavrcp)"
check 'disable applied' 1 "$(get applied)"

# Apply --no-restart honors the config (disabled -> true).
check 'apply ok' ok "$(sh "$CTL" apply --no-restart)"

# AUTO_START=false makes the boot apply a no-op: props must stay untouched.
: >"$SETLOG"
printf '%s' true >"$PROPS/bluetooth.profile.avrcp.target.enabled"
printf '%s' true >"$PROPS/persist.bluetooth.enablenewavrcp"
sh "$CTL" set AUTO_START false >/dev/null
check 'auto_start off apply ok' ok "$(sh "$CTL" apply --no-restart)"
check 'auto_start off keeps prop' true "$(prop bluetooth.profile.avrcp.target.enabled)"
check 'auto_start off keeps new prop' true "$(prop persist.bluetooth.enablenewavrcp)"
if sh "$CTL" log 50 | grep -q 'auto_start off, skip'; then
  pass=$((pass + 1)); printf 'PASS auto_start skip logged\n'
else
  fail=$((fail + 1)); printf 'FAIL auto_start skip not logged\n'
fi
sh "$CTL" set AUTO_START true >/dev/null

# Invalid key rejected.
if sh "$CTL" set BOGUS true >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL invalid key accepted\n'
else
  pass=$((pass + 1)); printf 'PASS invalid key rejected\n'
fi

# Boot mode must not fall back to setprop (it deadlocks post-fs-data).
: >"$SETLOG"
BT_RESETPROP_BIN="$TMP/missing-resetprop" sh "$CTL" apply --no-restart >/dev/null 2>&1
if [ -s "$SETLOG" ]; then
  fail=$((fail + 1)); printf 'FAIL boot mode called setprop\n'
else
  pass=$((pass + 1)); printf 'PASS boot mode avoided setprop\n'
fi

# Log is written.
sh "$CTL" enable >/dev/null 2>&1
if sh "$CTL" log 20 | grep -q 'AVRCP target disabled'; then
  pass=$((pass + 1)); printf 'PASS log contains disable event\n'
else
  fail=$((fail + 1)); printf 'FAIL log missing disable event\n'
fi

# Config is parsed, not executed.
printf 'ENABLED=true\nAUTO_START=false\nEVIL=$(touch "%s/pwned")\n' "$TMP" >"$BT_CONF"
check 'bt config enabled' true "$(get enabled)"
check 'bt config auto_start' false "$(get auto_start)"
if [ -f "$TMP/pwned" ]; then
  fail=$((fail + 1)); printf 'FAIL bt config executed shell code\n'
else
  pass=$((pass + 1)); printf 'PASS bt config not executed\n'
fi

# Already applied: enable must not restart Bluetooth.
: >"$SVCLOG"
BT_SKIP_RESTART=0 sh "$CTL" enable >/dev/null 2>&1
check 'no restart when already applied' '' "$(cat "$SVCLOG")"

# --- restore restarts Bluetooth only when props changed and BT is on ---
printf '%s' false >"$PROPS/bluetooth.profile.avrcp.target.enabled"
printf '%s' false >"$PROPS/persist.bluetooth.enablenewavrcp"
: >"$SVCLOG"
BT_SKIP_RESTART=0 BT_TEST_BT_ON=1 sh "$CTL" restore >/dev/null 2>&1
check 'restore enables prop' true "$(prop bluetooth.profile.avrcp.target.enabled)"
check 'restore enables new prop' true "$(prop persist.bluetooth.enablenewavrcp)"
check 'restore restarts bt when changed' 1 "$(grep -c 'svc bluetooth disable' "$SVCLOG" 2>/dev/null)"
: >"$SVCLOG"
BT_SKIP_RESTART=0 BT_TEST_BT_ON=1 sh "$CTL" restore >/dev/null 2>&1
check 'restore no restart when unchanged' '' "$(cat "$SVCLOG")"
printf '%s' false >"$PROPS/bluetooth.profile.avrcp.target.enabled"
printf '%s' false >"$PROPS/persist.bluetooth.enablenewavrcp"
: >"$SVCLOG"
BT_SKIP_RESTART=0 BT_TEST_BT_ON=0 sh "$CTL" restore >/dev/null 2>&1
check 'restore no restart when bt off' '' "$(cat "$SVCLOG")"
check 'restore enables prop when bt off' true "$(prop bluetooth.profile.avrcp.target.enabled)"

# --- lock: a held flock makes a mutating command return busy quickly ---
mkdir -p "$BT_DATA_DIR"
lockfile="$BT_DATA_DIR/bt.lock"
ready="$TMP/bt-lock.ready"
"$PYTHON" - "$lockfile" "$ready" <<'PY' &
import fcntl
import sys
import time

handle = open(sys.argv[1], 'a+')
fcntl.flock(handle, fcntl.LOCK_EX)
with open(sys.argv[2], 'w') as marker:
    marker.write('1')
time.sleep(15)
PY
holder=$!
i=0
while [ ! -f "$ready" ] && [ "$i" -lt 50 ]; do
  sleep 0.1
  i=$((i + 1))
done
start=$(date +%s)
out=$(BT_LOCK_TRIES=2 sh "$CTL" set ENABLED true 2>&1)
rc=$?
elapsed=$(( $(date +%s) - start ))
kill "$holder" 2>/dev/null
wait "$holder" 2>/dev/null
check 'bt lock busy exit 3' 3 "$rc"
check 'bt lock busy message' 'busy: another bt operation is running' "$out"
if [ "$elapsed" -lt 4 ]; then
  pass=$((pass + 1)); printf 'PASS bt lock returns quickly\n'
else
  fail=$((fail + 1)); printf 'FAIL bt lock took too long: %ss\n' "$elapsed"
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
