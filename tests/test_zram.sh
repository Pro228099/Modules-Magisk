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
PROPS=$TMP/props
mkdir -p "$BIN" "$SYS" "$DEV" "$VM" "$PROPS"
: >"$CALLS"
: >"$DEV/zram0"
printf 'running\n' >"$PROPS/init.svc.lmkd"
printf 'running\n' >"$PROPS/init.svc.vendor.swap-hal"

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
cat >"$BIN/fail-mkswap" <<'EOF'
#!/bin/sh
printf 'mkswap-fail %s\n' "$1" >>"$ZRAM_TEST_CALLS"
exit 1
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
cat >"$BIN/getprop" <<'EOF'
#!/bin/sh
cat "$ZRAM_TEST_PROPS/$1" 2>/dev/null
EOF
cat >"$BIN/resetprop" <<'EOF'
#!/bin/sh
case "$1" in
  -n) printf '%s' "$3" >"$ZRAM_TEST_PROPS/$2" ;;
  --delete) rm -f "$ZRAM_TEST_PROPS/$2" ;;
esac
printf 'resetprop %s\n' "$*" >>"$ZRAM_TEST_CALLS"
EOF
cat >"$BIN/setprop" <<'EOF'
#!/bin/sh
case "$1" in
  ctl.stop) printf 'stopped\n' >"$ZRAM_TEST_PROPS/init.svc.$2" ;;
  ctl.start) printf 'running\n' >"$ZRAM_TEST_PROPS/init.svc.$2" ;;
esac
printf 'setprop %s %s\n' "$1" "$2" >>"$ZRAM_TEST_CALLS"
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
export ZRAM_TEST_PROPS="$PROPS"
export ZRAM_GETPROP_BIN="$BIN/getprop"
export ZRAM_SETPROP_BIN="$BIN/setprop"
export ZRAM_RESETPROP_BIN="$BIN/resetprop"
export ZRAM_POST_CHECK_DELAY=0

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
check 'applied reason ok' ok "$(get applied_reason)"
check 'original saved' 1 "$(get original_saved)"

# Diagnostics: each mismatch must be reported by name.
printf '50\n' >"$VM/swappiness"
check 'reason vm' vm "$(get applied_reason)"
check 'vm fail key' swappiness "$(get vm_fail_key)"
printf '100\n' >"$VM/swappiness"
printf '[lz4] zstd\n' >"$SYS/comp_algorithm"
check 'reason algo' algo "$(get applied_reason)"
printf '[zstd]\n' >"$SYS/comp_algorithm"
printf '%s\n' "$((4075 * 1048576))" >"$SYS/disksize"
check 'size tolerance' 1 "$(get applied)"
printf '%s\n' "$((4096 * 1048576))" >"$SYS/disksize"
printf '1073741824\n' >"$SYS/disksize"
check 'reason size' size "$(get applied_reason)"
printf '4294967296\n' >"$SYS/disksize"
# MEM_LIMIT_MB=0 means "do not manage": a vendor limit is ignored.
printf '1048576\n' >"$SYS/mem_limit"
check 'vendor mem_limit ignored' 1 "$(get applied)"
sh "$CTL" set MEM_LIMIT_MB 2 >/dev/null
check 'reason mem_limit' mem_limit "$(get applied_reason)"
printf '0\n' >"$SYS/mem_limit"
sh "$CTL" set MEM_LIMIT_MB 0 >/dev/null
check 'reason restored' ok "$(get applied_reason)"
sh "$CTL" set VFS_CACHE_PRESSURE 80 >/dev/null
rm -f "$VM/vfs_cache_pressure"
check 'missing vm file skipped' 1 "$(get applied)"
sh "$CTL" set VFS_CACHE_PRESSURE "" >/dev/null
printf '100\n' >"$VM/vfs_cache_pressure"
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

# --- priority-only change: swapoff + swapon -p, no reset ---
sh "$CTL" set PRIORITY 50 >/dev/null
check 'reason priority' priority "$(get applied_reason)"
clear_calls
sh "$CTL" apply >/dev/null 2>&1
check 'priority applied value' 50 "$(get priority)"
check 'priority applied state' 1 "$(get applied)"
check 'priority change swapoff' 1 "$(calls | grep -c '^swapoff ')"
check 'priority change swapon -p' 1 "$(calls | grep -c '^swapon 50 ')"
check 'priority change no reset' 0 "$(calls | grep -c '^reset ')"
sh "$CTL" set PRIORITY 100 >/dev/null
sh "$CTL" apply >/dev/null 2>&1
check 'priority restored value' 100 "$(get priority)"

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
sh "$CTL" preset full >/dev/null
check 'preset full percent' 100 "$(get size_percent)"
check 'preset full mb cleared' 0 "$(get size_mb)"
check 'preset full target' 8192 "$(get target_mb)"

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

# --- boot: disabled never touches swap ---
clear_calls
sh "$CTL" apply --boot >/dev/null 2>&1
check 'boot off stays off' 0 "$(get swap_active)"
check 'boot off no swapoff' 0 "$(calls | grep -c '^swapoff ')"
check 'boot off no reset' 0 "$(calls | grep -c '^reset ')"

# A disabled-but-configured module must not swapoff/reset the ROM's zram at boot.
sh "$CTL" enable >/dev/null 2>&1
check 'boot test swap active' 1 "$(get swap_active)"
sh "$CTL" set ENABLED false >/dev/null
clear_calls
sh "$CTL" apply --boot >/dev/null 2>&1
check 'boot disabled keeps swap' 1 "$(get swap_active)"
check 'boot disabled no swapoff' 0 "$(calls | grep -c '^swapoff ')"
check 'boot disabled no reset' 0 "$(calls | grep -c '^reset ')"

# Enabled management applies the saved config at boot (no separate switch).
sh "$CTL" set ENABLED true >/dev/null
sh "$CTL" set SIZE_MB 1536 >/dev/null
clear_calls
sh "$CTL" apply --boot >/dev/null 2>&1
check 'boot enabled applied' 1536 "$(get disksize_mb)"
check 'boot enabled swap' 1 "$(get swap_active)"
check 'boot enabled swapoff' 1 "$(calls | grep -c '^swapoff ')"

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
# AUTO_START was removed: enabled management applies at boot automatically.
sh "$CTL" set AUTO_START true >/dev/null 2>&1
check 'set AUTO_START rejected' 2 "$?"

# --- restore saved system state ---
printf '5925502976\n' >"$SYS/disksize"
printf '1048576\n' >"$SYS/mem_limit"
printf '[lz4]\n' >"$SYS/comp_algorithm"
printf 'Filename Type Size Used Priority\n%s partition 5786620 0 -2\n' "$DEV/zram0" >"$SWAPS"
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
check 'restore disksize' 5651 "$(get disksize_mb)"
check 'restore mem_limit' 1048576 "$(cat "$SYS/mem_limit")"
check 'restore algo' lz4 "$(get algo_effective)"
check 'restore swap active' 1 "$(get swap_active)"
check 'restore negative priority plain swapon' 'swapon 0' "$(calls | grep '^swapon ' | head -1 | cut -d' ' -f1-2)"
check 'restore enabled false' false "$(get enabled)"

# --- restore follows original.DEVICE, not the current setting ---
mkdir -p "$TMP/sys/block/zram1"
printf '0\n' >"$TMP/sys/block/zram1/disksize"
printf '[lz4]\n' >"$TMP/sys/block/zram1/comp_algorithm"
printf '0\n' >"$TMP/sys/block/zram1/mem_limit"
: >"$DEV/zram1"
printf 'Filename Type Size Used Priority\n' >"$SWAPS"
printf 'DEVICE=zram1\nDISKSIZE=2147483648\nMEM_LIMIT=0\nALGO=lz4\nPRIORITY=100\nSWAP_ACTIVE=0\n' >"$TMP/data/original"
sh "$CTL" set DEVICE zram0 >/dev/null
clear_calls
check 'restore other device ok' ok "$(sh "$CTL" restore 2>&1)"
check 'restore uses original device' 2147483648 "$(cat "$TMP/sys/block/zram1/disksize")"
if calls | grep -q 'reset .*zram1$'; then
  pass=$((pass + 1)); printf 'PASS restore reset on zram1\n'
else
  fail=$((fail + 1)); printf 'FAIL restore did not reset zram1\n'
fi
check 'restore leaves current device' 5925502976 "$(cat "$SYS/disksize")"
sh "$CTL" set DEVICE zram0 >/dev/null

# --- LMKD defaults ---
check 'lmkd running' 1 "$(get lmkd_running)"
check 'lmkd disabled' false "$(get lmkd_enabled)"
check 'lmkd preset default' light "$(get lmkd_preset)"
check 'lmkd auto_start default' true "$(get lmkd_auto_start)"
check 'lmkd applied when disabled' 1 "$(get lmkd_applied)"
printf 'stopped\n' >"$PROPS/init.svc.vendor.swap-hal"
check 'vendor swap absent' 0 "$(get vendor_swap)"
printf 'running\n' >"$PROPS/init.svc.vendor.swap-hal"

# --- LMKD presets ---
check 'lmkd preset light ok' ok "$(sh "$CTL" lmkd-preset light 2>&1)"
check 'lmkd preset light name' light "$(get lmkd_preset)"
check 'lmkd light swap low' 5 "$(get lmkd_swap_free_low)"
check 'lmkd light psi partial' 100 "$(get lmkd_psi_partial_ms)"
check 'lmkd light psi complete' 1000 "$(get lmkd_psi_complete_ms)"
check 'lmkd light use psi' true "$(get lmkd_use_psi)"
check 'lmkd light critical' false "$(get lmkd_critical_upgrade)"
check 'lmkd light minfree' false "$(get lmkd_use_minfree)"
check 'lmkd preset balanced ok' ok "$(sh "$CTL" lmkd-preset balanced 2>&1)"
check 'lmkd balanced swap low' 3 "$(get lmkd_swap_free_low)"
check 'lmkd balanced psi partial' 150 "$(get lmkd_psi_partial_ms)"
check 'lmkd balanced psi complete' 1200 "$(get lmkd_psi_complete_ms)"
check 'lmkd preset aggressive ok' ok "$(sh "$CTL" lmkd-preset aggressive 2>&1)"
check 'lmkd aggressive swap low' 2 "$(get lmkd_swap_free_low)"
check 'lmkd aggressive psi partial' 200 "$(get lmkd_psi_partial_ms)"
check 'lmkd aggressive psi complete' 1500 "$(get lmkd_psi_complete_ms)"
sh "$CTL" set LMKD_SWAP_FREE_LOW 4 >/dev/null
check 'lmkd manual switches to custom' custom "$(get lmkd_preset)"

# --- LMKD apply / restore ---
sh "$CTL" lmkd-preset light >/dev/null
sh "$CTL" set LMKD_ENABLED true >/dev/null
clear_calls
check 'lmkd apply ok' ok "$(sh "$CTL" lmkd-apply 2>&1)"
check 'lmkd prop use_psi' true "$(cat "$PROPS/ro.lmk.use_psi" 2>/dev/null)"
check 'lmkd prop swap low' 5 "$(cat "$PROPS/ro.lmk.swap_free_low_percentage" 2>/dev/null)"
check 'lmkd prop psi partial' 100 "$(cat "$PROPS/ro.lmk.psi_partial_stall_ms" 2>/dev/null)"
check 'lmkd prop psi complete' 1000 "$(cat "$PROPS/ro.lmk.psi_complete_stall_ms" 2>/dev/null)"
check 'lmkd prop critical' false "$(cat "$PROPS/ro.lmk.critical_upgrade" 2>/dev/null)"
check 'lmkd prop minfree' false "$(cat "$PROPS/ro.lmk.use_minfree_levels" 2>/dev/null)"
check 'lmkd applied' 1 "$(get lmkd_applied)"
check 'lmkd fail key empty' '' "$(get lmkd_fail_key)"
printf 'false' >"$PROPS/ro.lmk.use_psi"
check 'lmkd applied mismatch' 0 "$(get lmkd_applied)"
check 'lmkd fail key' LMKD_USE_PSI "$(get lmkd_fail_key)"
printf 'true' >"$PROPS/ro.lmk.use_psi"
check 'lmkd restart called' 1 "$(calls | grep -c 'setprop ctl.restart lmkd')"
check 'lmkd original saved empty' 1 "$(grep -c '^ro.lmk.use_psi=$' "$TMP/data/lmkd.original" 2>/dev/null)"
clear_calls
check 'lmkd restore ok' ok "$(sh "$CTL" lmkd-restore 2>&1)"
check 'lmkd restore restarts after changes' 1 "$(calls | grep -c 'setprop ctl.restart lmkd')"
check 'lmkd prop restored' 0 "$([ -f "$PROPS/ro.lmk.use_psi" ] && echo 1 || echo 0)"
check 'lmkd disabled after restore' false "$(get lmkd_enabled)"
check 'lmkd auto_start unchanged after restore' true "$(get lmkd_auto_start)"
check 'lmkd original removed' 0 "$([ -f "$TMP/data/lmkd.original" ] && echo 1 || echo 0)"

# Without lmkd.original there is nothing to restore, so lmkd must not restart.
printf 'running\n' >"$PROPS/init.svc.lmkd"
clear_calls
check 'lmkd restore without original ok' ok "$(sh "$CTL" lmkd-restore 2>&1)"
check 'lmkd restore without original no restart' 0 "$(calls | grep -c 'setprop ctl.restart lmkd')"

# Restore must not disable the boot-time apply switch.
sh "$CTL" set LMKD_AUTO_START false >/dev/null
sh "$CTL" lmkd-restore >/dev/null
check 'lmkd restore keeps auto_start false' false "$(get lmkd_auto_start)"
sh "$CTL" set LMKD_AUTO_START true >/dev/null

# --- LMKD boot ---
sh "$CTL" lmkd-preset light >/dev/null
sh "$CTL" set LMKD_ENABLED true >/dev/null
sh "$CTL" set LMKD_AUTO_START true >/dev/null
clear_calls
sh "$CTL" lmkd-apply --boot >/dev/null 2>&1
check 'lmkd boot prop' 5 "$(cat "$PROPS/ro.lmk.swap_free_low_percentage" 2>/dev/null)"
check 'lmkd boot no restart' 0 "$(calls | grep -c 'setprop ctl.restart lmkd')"
check 'lmkd boot restart flag' 1 "$([ -f "$TMP/data/lmkd.restart" ] && echo 1 || echo 0)"
clear_calls
sh "$CTL" lmkd-apply --late >/dev/null 2>&1
check 'lmkd late restart' 1 "$(calls | grep -c 'setprop ctl.restart lmkd')"
check 'lmkd late flag cleared' 0 "$([ -f "$TMP/data/lmkd.restart" ] && echo 1 || echo 0)"
sh "$CTL" lmkd-restore >/dev/null

# lmkd not running yet: post-fs-data sets props, no restart is needed.
printf 'stopped\n' >"$PROPS/init.svc.lmkd"
sh "$CTL" lmkd-preset light >/dev/null
sh "$CTL" set LMKD_ENABLED true >/dev/null
sh "$CTL" set LMKD_AUTO_START true >/dev/null
clear_calls
sh "$CTL" lmkd-apply --boot >/dev/null 2>&1
check 'lmkd boot no-running flag' 0 "$([ -f "$TMP/data/lmkd.restart" ] && echo 1 || echo 0)"
sh "$CTL" lmkd-apply --late >/dev/null 2>&1
check 'lmkd late no-running restart' 0 "$(calls | grep -c 'setprop ctl.restart lmkd')"
printf 'running\n' >"$PROPS/init.svc.lmkd"
sh "$CTL" lmkd-restore >/dev/null

sh "$CTL" set LMKD_ENABLED true >/dev/null
sh "$CTL" set LMKD_AUTO_START false >/dev/null
clear_calls
sh "$CTL" lmkd-apply --boot >/dev/null 2>&1
check 'lmkd boot skip' '' "$(calls)"
sh "$CTL" set LMKD_ENABLED false >/dev/null
sh "$CTL" set LMKD_AUTO_START true >/dev/null
clear_calls
sh "$CTL" lmkd-apply --boot >/dev/null 2>&1
check 'lmkd boot disabled skip' '' "$(calls)"

# --- Vendor swap service ---
check 'vendor service' vendor.swap-hal "$(get vendor_swap_service)"
check 'vendor state running' running "$(get vendor_swap_state)"
check 'vendor stop cfg default' false "$(get vendor_swap_stop)"
clear_calls
check 'vendor stop ok' ok "$(sh "$CTL" vendor-stop 2>&1)"
check 'vendor stop call' 1 "$(calls | grep -c 'setprop ctl.stop vendor.swap-hal')"
check 'vendor state stopped' stopped "$(get vendor_swap_state)"
clear_calls
check 'vendor start ok' ok "$(sh "$CTL" vendor-start 2>&1)"
check 'vendor start call' 1 "$(calls | grep -c 'setprop ctl.start vendor.swap-hal')"
check 'vendor state running' running "$(get vendor_swap_state)"
sh "$CTL" set STOP_VENDOR_SWAP true >/dev/null
clear_calls
sh "$CTL" vendor-apply >/dev/null 2>&1
check 'vendor apply stop' 1 "$(calls | grep -c 'setprop ctl.stop vendor.swap-hal')"
sh "$CTL" vendor-start >/dev/null
sh "$CTL" set STOP_VENDOR_SWAP false >/dev/null
clear_calls
sh "$CTL" vendor-apply >/dev/null 2>&1
check 'vendor apply disabled noop' '' "$(calls)"

# --- LMKD old config: preset name set but all keys empty ---
for k in LMKD_USE_PSI LMKD_SWAP_FREE_LOW LMKD_PSI_PARTIAL_MS LMKD_PSI_COMPLETE_MS LMKD_THR_MIN LMKD_THR_MAX LMKD_CRITICAL_UPGRADE LMKD_UPGRADE_PRESSURE LMKD_DOWNGRADE_PRESSURE LMKD_KILL_HEAVIEST LMKD_KILL_TIMEOUT_MS LMKD_USE_MINFREE; do
  sh "$CTL" set "$k" "" >/dev/null
done
sh "$CTL" set LMKD_PRESET light >/dev/null
sh "$CTL" set LMKD_ENABLED true >/dev/null
sh "$CTL" lmkd-apply >/dev/null 2>&1
check 'lmkd autofill swap low' 5 "$(get lmkd_swap_free_low)"
check 'lmkd autofill prop' 5 "$(cat "$PROPS/ro.lmk.swap_free_low_percentage" 2>/dev/null)"
check 'lmkd autofill applied' 1 "$(get lmkd_applied)"
sh "$CTL" lmkd-restore >/dev/null

# Partial preset: only one core key set; apply must fill the rest.
for k in LMKD_USE_PSI LMKD_SWAP_FREE_LOW LMKD_PSI_PARTIAL_MS LMKD_PSI_COMPLETE_MS LMKD_CRITICAL_UPGRADE LMKD_USE_MINFREE; do
  sh "$CTL" set "$k" "" >/dev/null
done
sh "$CTL" set LMKD_SWAP_FREE_LOW 5 >/dev/null
sh "$CTL" set LMKD_PRESET light >/dev/null
sh "$CTL" set LMKD_ENABLED true >/dev/null
sh "$CTL" lmkd-apply >/dev/null 2>&1
check 'partial preset use_psi' true "$(get lmkd_use_psi)"
check 'partial preset psi partial' 100 "$(get lmkd_psi_partial_ms)"
check 'partial preset psi complete' 1000 "$(get lmkd_psi_complete_ms)"
check 'partial preset applied' 1 "$(get lmkd_applied)"
sh "$CTL" lmkd-restore >/dev/null

# --- LMKD validation ---
if sh "$CTL" lmkd-preset bogus >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL invalid lmkd preset accepted\n'
else
  pass=$((pass + 1)); printf 'PASS invalid lmkd preset rejected\n'
fi
if sh "$CTL" set LMKD_SWAP_FREE_LOW 101 >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL invalid lmkd value accepted\n'
else
  pass=$((pass + 1)); printf 'PASS invalid lmkd value rejected\n'
fi

# --- >4 GiB arithmetic (32-bit shell overflow regression) ---
check 'helper bytes to mb' 5651 "$(sh "$CTL" _bytes-to-mb 5925502976)"
check 'helper mb to bytes' 5947523072 "$(sh "$CTL" _mb-to-bytes 5672)"
sh "$CTL" set SIZE_MB 5672 >/dev/null
sh "$CTL" set ENABLED true >/dev/null
sh "$CTL" set CONFIGURED true >/dev/null
printf '1073741824\n' >"$SYS/disksize"
sh "$CTL" apply >/dev/null 2>&1
check 'large disksize bytes' 5947523072 "$(cat "$SYS/disksize")"
check 'large disksize mb' 5672 "$(get disksize_mb)"
check 'large target mb' 5672 "$(get target_mb)"
check 'large applied' 1 "$(get applied)"
check 'large reason ok' ok "$(get applied_reason)"
printf '5925502976\n' >"$SYS/disksize"
check 'large readback 5651' 5651 "$(get disksize_mb)"
check 'large readback applied' 1 "$(get applied)"

# --- manual VM keys must be accepted (uppercase UI keys) ---
printf '100\n' >"$VM/swappiness"
check 'set swappiness ok' ok "$(sh "$CTL" set SWAPPINESS 150 2>&1)"
check 'swappiness saved' 150 "$(get swappiness)"
sh "$CTL" apply >/dev/null 2>&1
check 'swappiness applied' 150 "$(cat "$VM/swappiness")"
check 'swappiness reported' 150 "$(get swappiness)"

# --- a failed apply rolls back to the saved original state ---
printf 'Filename Type Size Used Priority\n%s partition 5947523072 0 100\n' "$DEV/zram0" >"$SWAPS"
printf '5947523072\n' >"$SYS/disksize"
printf 'DEVICE=zram0\nDISKSIZE=5947523072\nMEM_LIMIT=0\nALGO=zstd\nPRIORITY=100\nSWAP_ACTIVE=1\n' >"$TMP/data/original"
sh "$CTL" set SIZE_MB 2048 >/dev/null
clear_calls
rc=0
ZRAM_MKSWAP_BIN="$BIN/fail-mkswap" sh "$CTL" apply >/dev/null 2>&1 || rc=$?
check 'failed apply exits 1' 1 "$rc"
check 'rollback restores disksize' 5947523072 "$(cat "$SYS/disksize")"
check 'rollback logged' 1 "$(sh "$CTL" log 500 | grep -c 'rollback')"

# --- lock: a live pid blocks mutating commands ---
mkdir -p "$TMP/data/zram.lock"
printf '%s\n' "$$" >"$TMP/data/zram.lock/pid"
if ZRAM_LOCK_TRIES=2 sh "$CTL" set ENABLED true >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL lock blocked mutating command\n'
else
  pass=$((pass + 1)); printf 'PASS lock blocked mutating command\n'
fi
rm -rf "$TMP/data/zram.lock"

# --- lock: a directory without pid is not broken before the retry budget ---
mkdir -p "$TMP/data/zram.lock"
rm -f "$TMP/data/zram.lock/pid"
ZRAM_LOCK_TRIES=2 sh "$CTL" set ENABLED true >/dev/null 2>&1 &
lock_waiter=$!
sleep 0.05
check 'pid-less lock kept during budget' 1 "$([ -d "$TMP/data/zram.lock" ] && echo 1 || echo 0)"
check 'pid-less lock has no pid during budget' '' "$(cat "$TMP/data/zram.lock/pid" 2>/dev/null)"
if wait "$lock_waiter"; then
  pass=$((pass + 1)); printf 'PASS pid-less lock broken after budget\n'
else
  fail=$((fail + 1)); printf 'FAIL pid-less lock not broken after budget\n'
fi
check 'pid-less lock released after budget' 0 "$([ -d "$TMP/data/zram.lock" ] && echo 1 || echo 0)"

# --- lock: after the budget the lock is recreated with our pid ---
sh "$CTL" set SIZE_MB 4096 >/dev/null
mkdir -p "$TMP/data/zram.lock"
rm -f "$TMP/data/zram.lock/pid"
ZRAM_POST_CHECK_DELAY=1 ZRAM_LOCK_TRIES=3 sh "$CTL" apply >/dev/null 2>&1 &
lock_holder=$!
lock_pid=''
i=0
while [ "$i" -lt 80 ]; do
  lock_pid=$(cat "$TMP/data/zram.lock/pid" 2>/dev/null)
  [ -n "$lock_pid" ] && break
  sleep 0.05
  i=$((i + 1))
done
check 'pid-less lock recreated with our pid' "$lock_holder" "$lock_pid"
wait "$lock_holder"
check 'pid-less lock released after apply' 0 "$([ -d "$TMP/data/zram.lock" ] && echo 1 || echo 0)"

# --- lock: a dead holder is broken immediately ---
mkdir -p "$TMP/data/zram.lock"
printf '99999999\n' >"$TMP/data/zram.lock/pid"
if ZRAM_LOCK_TRIES=2 sh "$CTL" set ENABLED true >/dev/null 2>&1; then
  pass=$((pass + 1)); printf 'PASS stale lock broken\n'
else
  fail=$((fail + 1)); printf 'FAIL stale lock not broken\n'
fi
check 'stale lock removed' 0 "$([ -d "$TMP/data/zram.lock" ] && echo 1 || echo 0)"

# --- lock: a lock from a previous boot is stale even with a live pid ---
mkdir -p "$TMP/data/zram.lock"
printf '%s\n' "$$" >"$TMP/data/zram.lock/pid"
printf 'old-boot\n' >"$TMP/data/zram.lock/boot_id"
printf 'new-boot\n' >"$TMP/boot_current"
if MM_BOOT_ID_FILE="$TMP/boot_current" ZRAM_LOCK_TRIES=2 sh "$CTL" set ENABLED true >/dev/null 2>&1; then
  pass=$((pass + 1)); printf 'PASS boot id stale lock broken\n'
else
  fail=$((fail + 1)); printf 'FAIL boot id stale lock not broken\n'
fi
check 'boot id stale lock removed' 0 "$([ -d "$TMP/data/zram.lock" ] && echo 1 || echo 0)"

# --- log ---
if sh "$CTL" log 200 | grep -q 'applied'; then
  pass=$((pass + 1)); printf 'PASS log contains applied event\n'
else
  fail=$((fail + 1)); printf 'FAIL log missing applied event\n'
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
