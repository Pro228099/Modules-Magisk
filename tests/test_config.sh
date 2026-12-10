#!/bin/sh
# Config files must be parsed as KEY=value, never sourced as shell code.
set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

export DNS_DATA_DIR="$TMP/dns"
export CONF_FILE="$TMP/dns/dns.conf"
export LOG_FILE="$TMP/dns/dns.log"
mkdir -p "$DNS_DATA_DIR"
# shellcheck disable=SC1091
. "$ROOT/module/bin/dns-common.sh"

cat >"$CONF_FILE" <<EOF
ENABLED=true
AUTO_START=false
EVENT_MODE=false
DNS_MODE=hostname
CHECK_INTERVAL=7
EVIL=\$(touch "$TMP/pwned")
EOF

load_config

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

check 'enabled parsed' true "$ENABLED"
check 'auto_start parsed' false "$AUTO_START"
check 'event_mode parsed' false "$EVENT_MODE"
check 'dns_mode parsed' hostname "$DNS_MODE"
check 'check_interval parsed' 7 "$CHECK_INTERVAL"
if [ -f "$TMP/pwned" ]; then
  fail=$((fail + 1)); printf 'FAIL config executed shell code\n'
else
  pass=$((pass + 1)); printf 'PASS config not executed\n'
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
