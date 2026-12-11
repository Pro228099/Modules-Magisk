#!/bin/sh
# Tests for the removed Private DNS migration (dns-cleanup.sh).
set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/bin/dns-cleanup.sh
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

BIN=$TMP/bin
DNS=$TMP/dns
PROC=$TMP/proc
mkdir -p "$BIN" "$DNS" "$PROC/123"

cat >"$BIN/settings" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$DNS_TEST_SETTINGS"
EOF
cat >"$BIN/kill" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$DNS_TEST_KILL"
EOF
cat >"$BIN/settings_fail" <<'EOF'
#!/bin/sh
exit 1
EOF
chmod +x "$BIN"/*

export DNS_TEST_SETTINGS="$TMP/settings.log"
export DNS_TEST_KILL="$TMP/kill.log"

cat >"$DNS/state" <<'EOF'
mode=hostname
specifier=xbox-dns.ru
managed=1
EOF
printf '123\n' >"$DNS/watcher.pid"
printf 'sh /data/adb/modules/modules_magisk/bin/dns-common.sh\000' >"$PROC/123/cmdline"

pass=0
fail=0
check() {
  desc=$1
  expected=$2
  actual=$3
  if [ "$actual" = "$expected" ]; then
    pass=$((pass + 1)); printf 'PASS %s\n' "$desc"
  else
    fail=$((fail + 1)); printf 'FAIL %s: expected [%s], got [%s]\n' "$desc" "$expected" "$actual"
  fi
}
has() {
  desc=$1
  needle=$2
  hay=$3
  case "$hay" in
    *"$needle"*) pass=$((pass + 1)); printf 'PASS %s\n' "$desc" ;;
    *) fail=$((fail + 1)); printf 'FAIL %s: missing [%s]\n' "$desc" "$needle" ;;
  esac
}

out=$(DNS_DATA_DIR="$DNS" DNS_STATE_FILE="$DNS/state" DNS_PROC_DIR="$PROC" \
  DNS_SETTINGS_BIN="$BIN/settings" DNS_KILL_BIN="$BIN/kill" sh "$CTL" 2>&1)
check 'cleanup ok' 'ok' "$out"
has 'restores dns mode' 'put global private_dns_mode hostname' "$(cat "$TMP/settings.log" 2>/dev/null)"
has 'restores dns specifier' 'put global private_dns_specifier xbox-dns.ru' "$(cat "$TMP/settings.log" 2>/dev/null)"
has 'kills old daemon' '123' "$(cat "$TMP/kill.log" 2>/dev/null)"
check 'dns dir removed' '0' "$([ -d "$DNS" ] && echo 1 || echo 0)"

# managed=0: nothing to restore, but the old dir is still removed.
DNS2=$TMP/dns2
mkdir -p "$DNS2"
printf 'mode=off\nspecifier=\n' >"$DNS2/state"
: >"$TMP/settings.log"
out=$(DNS_DATA_DIR="$DNS2" DNS_STATE_FILE="$DNS2/state" DNS_PROC_DIR="$PROC" \
  DNS_SETTINGS_BIN="$BIN/settings" DNS_KILL_BIN="$BIN/kill" sh "$CTL" 2>&1)
check 'cleanup without managed ok' 'ok' "$out"
check 'no settings without managed' '' "$(cat "$TMP/settings.log" 2>/dev/null)"
check 'dns2 dir removed' '0' "$([ -d "$DNS2" ] && echo 1 || echo 0)"

# If settings is unavailable, keep the state so service.sh can retry at boot.
DNS3=$TMP/dns3
mkdir -p "$DNS3"
cat >"$DNS3/state" <<'EOF'
mode=hostname
specifier=xbox-dns.ru
managed=1
EOF
if DNS_DATA_DIR="$DNS3" DNS_STATE_FILE="$DNS3/state" DNS_PROC_DIR="$PROC" \
  DNS_SETTINGS_BIN="$BIN/settings_fail" DNS_KILL_BIN="$BIN/kill" sh "$CTL" >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL cleanup failure accepted\n'
else
  pass=$((pass + 1)); printf 'PASS cleanup failure reported\n'
fi
check 'state kept for retry' '1' "$([ -f "$DNS3/state" ] && echo 1 || echo 0)"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
