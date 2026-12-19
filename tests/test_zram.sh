#!/bin/sh
# Тесты zramctl: конфиг, размер/алгоритм, порядок swapoff/reset/mkswap/swapon,
# boot-режим, восстановление и безопасный разбор конфига.
set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/bin/zramctl
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

BIN=$TMP/bin
SYS=$TMP/sys/block/zram0
DEV=$TMP/dev/block
VM=$TMP/vm
CALLS=$TMP/calls
SWAPS=$TMP/swaps
mkdir -p "$BIN" "$SYS" "$DEV" "$VM"
: >"$CALLS"
: >"$DEV/zram0"

printf '0\n' >"$SYS/disksize"
printf 'lzo lz4 [zstd]\n' >"$SYS/comp_algorithm"
printf '0\n' >"$SYS/mem_used"
printf '0\n' >"$SYS/mem_limit"
printf '0 0 0 0 0 0 0 0 0\n' >"$SYS/mm_stat"
printf '0\n' >"$SYS/stat"
printf '0\n' >"$SYS/reset"

printf 'Filename Type Size Used Priority\n' >"$SWAPS"
printf 'MemTotal:        8388608 kB\n' >"$TMP/meminfo"
printf '60\n' >"$VM/swappiness"
printf '3\n' >"$VM/page-cluster"
printf '100\n' >"$VM/vfs_cache_pressure"
printf '15000\n' >"$VM/watermark_boost_factor"
printf '10\n' >"$VM/watermark_scale_factor"

cat >"$BIN/reset" <<'EOF'
#!/bin/sh
printf 'reset %s\n' "$1" >>"$ZRAM_TEST_CALLS"
printf '0\n' >"$1/disksize"
printf '0\n' >"$1/mem_limit"
EOF
cat >"$BIN/mkswap" <<'EOF'
#!/bin/sh
printf 'mkswap %s\n' "$1" >>"$ZRAM_TEST_CALLS"
EOF
cat >"$BIN/swapon" <<'EOF'
#!/bin/sh
node=""
prio=0
while [ $# -gt 0 ]; do
  case "$1" in
    -p) prio=$2; shift 2 ;;
    *) node=$1; shift ;;
  esac
done
printf 'swapon %s %s\n' "$prio" "$node" >>"$ZRAM_TEST_CALLS"
[ -s "$ZRAM_TEST_SWAPS" ] || printf 'Filename Type Size Used Priority\n' >"$ZRAM_TEST_SWAPS"
disksize=$(cat "$ZRAM_TEST_SYS/disksize")
printf '%s partition %s 0 %s\n' "$node" "$((disksize / 1024))" "$prio" >>"$ZRAM_TEST_SWAPS"
EOF
cat >"$BIN/swapoff" <<'EOF'
#!/bin/sh
printf 'swapoff %s\n' "$1" >>"$ZRAM_TEST_CALLS"
tmp="$ZRAM_TEST_SWAPS.tmp"
awk -v n="$1" 'NR==1 || $1!=n' "$ZRAM_TEST_SWAPS" >"$tmp" && mv "$tmp" "$ZRAM_TEST_SWAPS"
EOF
chmod +x "$BIN"/*

export PATH=/usr/bin:/bin
export ZRAM_TEST_CALLS="$CALLS"
export ZRAM_TEST_SYS="$SYS"
export ZRAM_TEST_SWAPS="$SWAPS"
export ZRAM_SYS_BLOCK="$TMP/sys/block"
export ZRAM_SWAPS_FILE="$SWAPS"
export ZRAM_MEMINFO_FILE="$TMP/meminfo"
export ZRAM_VM_DIR="$VM"
export ZRAM_DEV_BLOCK="$DEV"
export ZRAM_DEV_PLAIN="$TMP/dev"
export ZRAM_DATA_DIR="$TMP/data"
export ZRAM_CONF="$TMP/data/zram.conf"
export ZRAM_LOG="$TMP/data/zram.log"
export ZRAM_MKSWAP_BIN="$BIN/mkswap"
export ZRAM_SWAPON_BIN="$BIN/swapon"
export ZRAM_SWAPOFF_BIN="$BIN/swapoff"
export ZRAM_RESET_BIN="$BIN/reset"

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
calls() { cat "$CALLS" 2>/dev/null; }
clear_calls() { : >"$CALLS"; }

# --- defaults ---
check 'supported' 1 "$(get supported)"
check 'configured' false "$(get configured)"
check 'enabled' false "$(get enabled)"
check 'auto_start' true "$(get auto_start)"
check 'target 50%' 4096 "$(get target_mb)"
check 'disksize 0' 0 "$(get disksize_mb)"
check 'algo available' 'lzo lz4 zstd' "$(get algo_available)"
check 'algo effective' zstd "$(get algo_effective)"
check 'swap inactive' 0 "$(get swap_active)"
check 'applied off' 0 "$(get applied)"

# A system swap file must be reported separately and never touched.
printf '/data/swapfile file 12582908 1048576 100\n' >>"$SWAPS"
check 'other swap detected' 1 "$(get other_swap)"
check 'other swap size' 12287 "$(get other_swap_mb)"

# --- enable ---
clear_calls
check 'enable ok' ok "$(sh "$CTL" enable 2>&1)"
check 'enabled true' true "$(get enabled)"
check 'configured true' true "$(get configured)"
check 'disksize 4096' 4096 "$(get disksize_mb)"
check 'swap active' 1 "$(get swap_active)"
check 'swap total' 4096 "$(get swap_total_mb)"
check 'applied on' 1 "$(get applied)"
check 'original saved' 1 "$(get original_saved)"
check 'swappiness applied' 100 "$(cat "$VM/swappiness")"
check 'page cluster applied' 0 "$(cat "$VM/page-cluster")"
if calls | grep -q '^swapoff '; then
  fail=$((fail + 1)); printf 'FAIL first enable must not swapoff\n'
else
  pass=$((pass + 1)); printf 'PASS first enable did not swapoff\n'
fi
order=$(awk '/^mkswap /{m=NR} /^swapon /{s=NR} END{ if (m && s && m < s) print "ok"; else print "bad" }' "$CALLS")
check 'mkswap before swapon' ok "$order"

# --- idempotent apply ---
clear_calls
sh "$CTL" apply >/dev/null 2>&1
check 'no calls when applied' '' "$(calls)"

# --- resize: swapoff -> reset -> mkswap -> swapon ---
sh "$CTL" set SIZE_MB 2048 >/dev/null
clear_calls
sh "$CTL" apply >/dev/null 2>&1
check 'resize disksize' 2048 "$(get disksize_mb)"
check 'resize target' 2048 "$(get target_mb)"
check 'resize applied' 1 "$(get applied)"
order=$(awk '/^swapoff /{a=NR} /^reset /{b=NR} /^mkswap /{c=NR} /^swapon /{d=NR} END{ if (a && b && c && d && a < b && b < c && c < d) print "ok"; else print "bad" }' "$CALLS")
check 'resize order' ok "$order"

# --- presets ---
sh "$CTL" preset economy >/dev/null
check 'preset percent' 25 "$(get size_percent)"
check 'preset mb cleared' 0 "$(get size_mb)"
check 'preset target' 2048 "$(get target_mb)"

# Saved config values are exposed separately from the live ones.
sh "$CTL" set MEM_LIMIT_MB 512 >/dev/null
sh "$CTL" set PRIORITY 50 >/dev/null
check 'mem_limit cfg' 512 "$(get mem_limit_cfg_mb)"
check 'priority cfg' 50 "$(get priority_cfg)"
sh "$CTL" set MEM_LIMIT_MB 0 >/dev/null
sh "$CTL" set PRIORITY 100 >/dev/null

# --- algorithm fallback ---
printf 'lzo [lz4]\n' >"$SYS/comp_algorithm"
sh "$CTL" set ALGO zstd >/dev/null
sh "$CTL" set SIZE_MB 1024 >/dev/null
clear_calls
sh "$CTL" apply >/dev/null 2>&1
check 'fallback effective' lz4 "$(get algo_effective)"
check 'fallback target' lz4 "$(get algo_target)"
check 'fallback size' 1024 "$(get disksize_mb)"
if sh "$CTL" log 100 | grep -q 'algo zstd unavailable'; then
  pass=$((pass + 1)); printf 'PASS fallback logged\n'
else
  fail=$((fail + 1)); printf 'FAIL fallback not logged\n'
fi

# --- disable ---
clear_calls
check 'disable ok' ok "$(sh "$CTL" disable 2>&1)"
check 'disabled enabled' false "$(get enabled)"
check 'disabled swap' 0 "$(get swap_active)"
check 'disabled disksize' 0 "$(get disksize_mb)"
check 'disabled applied' 1 "$(get applied)"
check 'disable swapoff' 1 "$(calls | grep -c '^swapoff ')"
check 'disable reset' 1 "$(calls | grep -c '^reset ')"
check 'vm swappiness restored' 60 "$(cat "$VM/swappiness")"
check 'vm page cluster restored' 3 "$(cat "$VM/page-cluster")"

# --- boot: disabled + auto_start=true stays off, auto_start=false skips ---
clear_calls
sh "$CTL" apply --boot >/dev/null 2>&1
check 'boot off stays off' 0 "$(get swap_active)"
sh "$CTL" set AUTO_START false >/dev/null
clear_calls
sh "$CTL" apply --boot >/dev/null 2>&1
check 'boot skip when auto_start false' '' "$(calls)"

# --- unsupported kernel ---
mkdir -p "$TMP/empty"
out=$(ZRAM_SYS_BLOCK="$TMP/empty" sh "$CTL" status 2>/dev/null)
check 'unsupported flag' 0 "$(printf '%s\n' "$out" | sed -n 's/^supported=//p')"
if ZRAM_SYS_BLOCK="$TMP/empty" sh "$CTL" apply --boot >/dev/null 2>&1; then
  pass=$((pass + 1)); printf 'PASS unsupported boot exits 0\n'
else
  fail=$((fail + 1)); printf 'FAIL unsupported boot failed\n'
fi

# --- config is parsed, not executed ---
printf 'ENABLED=true\nSIZE_MB=1024\nEVIL=$(touch "%s/pwned")\n' "$TMP" >"$ZRAM_CONF"
check 'config enabled' true "$(get enabled)"
check 'config size' 1024 "$(get size_mb)"
if [ -f "$TMP/pwned" ]; then
  fail=$((fail + 1)); printf 'FAIL zram config executed shell code\n'
else
  pass=$((pass + 1)); printf 'PASS zram config not executed\n'
fi

# --- invalid key rejected ---
if sh "$CTL" set BOGUS true >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL invalid key accepted\n'
else
  pass=$((pass + 1)); printf 'PASS invalid key rejected\n'
fi

# --- restore saved system state ---
printf '2147483648\n' >"$SYS/disksize"
printf '[lz4]\n' >"$SYS/comp_algorithm"
printf 'Filename Type Size Used Priority\n%s partition 2097152 0 -2\n' "$DEV/zram0" >"$SWAPS"
rm -f "$TMP/data/original" "$TMP/data/original.vm" "$TMP/data/zram.conf"
clear_calls
sh "$CTL" enable >/dev/null 2>&1
check 'restore original saved' 1 "$(get original_saved)"
check 'restore original priority' -2 "$(sed -n 's/^PRIORITY=//p' "$TMP/data/original")"
sh "$CTL" set SIZE_MB 1024 >/dev/null
sh "$CTL" apply >/dev/null 2>&1
check 'restore changed size' 1024 "$(get disksize_mb)"
clear_calls
check 'restore ok' ok "$(sh "$CTL" restore 2>&1)"
check 'restore disksize' 2048 "$(get disksize_mb)"
check 'restore algo' lz4 "$(get algo_effective)"
check 'restore swap active' 1 "$(get swap_active)"
check 'restore negative priority plain swapon' 'swapon 0' "$(calls | grep '^swapon ' | head -1 | cut -d' ' -f1-2)"
check 'restore enabled false' false "$(get enabled)"
check 'restore auto_start false' false "$(get auto_start)"

# --- log ---
if sh "$CTL" log 200 | grep -q 'applied'; then
  pass=$((pass + 1)); printf 'PASS log contains applied event\n'
else
  fail=$((fail + 1)); printf 'FAIL log missing applied event\n'
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
