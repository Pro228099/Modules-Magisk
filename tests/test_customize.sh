#!/bin/sh
# Tests the arm64-only guard in customize.sh.
set -u

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/customize.sh
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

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

has() {
  desc=$1
  needle=$2
  hay=$3
  case "$hay" in
    *"$needle"*) pass=$((pass + 1)); printf 'PASS %s\n' "$desc" ;;
    *) fail=$((fail + 1)); printf 'FAIL %s: missing [%s]\n' "$desc" "$needle" ;;
  esac
}

hasnt() {
  desc=$1
  needle=$2
  hay=$3
  case "$hay" in
    *"$needle"*) fail=$((fail + 1)); printf 'FAIL %s: unexpected [%s]\n' "$desc" "$needle" ;;
    *) pass=$((pass + 1)); printf 'PASS %s\n' "$desc" ;;
  esac
}

run_case() {
  label=$1
  abi=$2
  abilist=$3
  sdk=${4:-34}
  work=$TMP/$label
  mkdir -p "$work/module/bin"
  printf 'ENABLED=false\n' >"$work/module/bt.conf"
  printf 'ENABLED=false\n' >"$work/module/zram.conf"
  cat >"$work/module/bin/hostsctl" <<'EOF'
#!/bin/sh
exit 0
EOF
  chmod +x "$work/module/bin/hostsctl"

  MM_TEST_ABI=$abi MM_TEST_ABILIST=$abilist MM_TEST_SDK=$sdk \
  MODPATH=$work/module MODULES_MAGISK_DATA_DIR=$work/data \
  sh -c '
    getprop() {
      case "$1" in
        ro.product.cpu.abi) printf "%s\n" "$MM_TEST_ABI" ;;
        ro.product.cpu.abilist) printf "%s\n" "$MM_TEST_ABILIST" ;;
        ro.build.version.sdk) printf "%s\n" "$MM_TEST_SDK" ;;
        *) printf "\n" ;;
      esac
    }
    ui_print() { printf "UI:%s\n" "$*"; }
    abort() { printf "ABORT\n"; exit 1; }
    . "$1"
  ' sh "$CTL" >"$work/out" 2>&1
  CASE_RC=$?
}

# armeabi-v7a must abort before creating DATA_DIR.
run_case armv7 armeabi-v7a '' 
check 'armv7 exit code' 1 "$CASE_RC"
has 'armv7 abort called' 'ABORT' "$(cat "$TMP/armv7/out")"
has 'armv7 RU message' 'Только arm64' "$(cat "$TMP/armv7/out")"
has 'armv7 EN message' '32-bit devices are not supported' "$(cat "$TMP/armv7/out")"
check 'armv7 created no data dir' 0 "$([ -d "$TMP/armv7/data" ] && echo 1 || echo 0)"

# arm64-v8a must continue.
run_case arm64 arm64-v8a ''
check 'arm64 exit code' 0 "$CASE_RC"
hasnt 'arm64 did not abort' 'ABORT' "$(cat "$TMP/arm64/out")"
check 'arm64 created data dir' 1 "$([ -d "$TMP/arm64/data" ] && echo 1 || echo 0)"
check 'arm64 copied bt config' 1 "$([ -f "$TMP/arm64/data/bluetooth/bt.conf" ] && echo 1 || echo 0)"

# Empty abi falls back to abilist containing arm64-v8a.
run_case abilist_arm64 '' 'armeabi-v7a,arm64-v8a'
check 'abilist arm64 exit code' 0 "$CASE_RC"
hasnt 'abilist arm64 did not abort' 'ABORT' "$(cat "$TMP/abilist_arm64/out")"
check 'abilist arm64 created data dir' 1 "$([ -d "$TMP/abilist_arm64/data" ] && echo 1 || echo 0)"

# Empty abi with a 32-bit abilist must abort.
run_case abilist_armv7 '' 'armeabi-v7a'
check 'abilist armv7 exit code' 1 "$CASE_RC"
has 'abilist armv7 abort called' 'ABORT' "$(cat "$TMP/abilist_armv7/out")"
check 'abilist armv7 created no data dir' 0 "$([ -d "$TMP/abilist_armv7/data" ] && echo 1 || echo 0)"

# Android 8 (API 26) is the minimum; minApi is not enforced by managers.
run_case sdk25 arm64-v8a "" 25
check 'sdk25 exit code' 1 "$CASE_RC"
has 'sdk25 abort called' 'ABORT' "$(cat "$TMP/sdk25/out")"
has 'sdk25 RU message' 'Только Android 8+' "$(cat "$TMP/sdk25/out")"
has 'sdk25 EN message' 'Android 8+ (API 26) is required' "$(cat "$TMP/sdk25/out")"
check 'sdk25 created no data dir' 0 "$([ -d "$TMP/sdk25/data" ] && echo 1 || echo 0)"

run_case sdk26 arm64-v8a "" 26
check 'sdk26 exit code' 0 "$CASE_RC"
hasnt 'sdk26 did not abort' 'ABORT' "$(cat "$TMP/sdk26/out")"
check 'sdk26 created data dir' 1 "$([ -d "$TMP/sdk26/data" ] && echo 1 || echo 0)"

# --- uninstall.sh: a failed DNS restore keeps dns/ for a retry ---
run_uninstall() {
  label=$1
  dns_rc=$2
  work=$TMP/$label
  mkdir -p "$work/module/bin" "$work/data/dns" "$work/data/hosts" "$work/data/notifications" "$work/data/tasks"
  cp "$ROOT/module/uninstall.sh" "$work/module/uninstall.sh"
  # uninstall.sh sources notif-lib.sh (which runs `set -f`); keep the real file
  # so the cleanup loop is exercised with globbing disabled by the library.
  cp "$ROOT/module/bin/notif-lib.sh" "$work/module/bin/notif-lib.sh"
  printf 'managed=1\n' >"$work/data/dns/state"
  printf 'blocked=1\n' >"$work/data/hosts/state"
  printf 'daemon=1\n' >"$work/data/notifications/state"
  printf 'com.example\n' >"$work/data/tasks/debloat.bak"
  cat >"$work/module/bin/dns-cleanup.sh" <<EOF
#!/bin/sh
exit $dns_rc
EOF
  cat >"$work/module/bin/btctl" <<'EOF'
#!/bin/sh
exit 0
EOF
  cat >"$work/module/bin/zramctl" <<'EOF'
#!/bin/sh
exit 0
EOF
  cat >"$work/module/bin/hostsctl" <<'EOF'
#!/bin/sh
printf 'hosts\n' >>"$MODULES_MAGISK_DATA_DIR/../calls.log"
: >"$MODULES_MAGISK_DATA_DIR/hosts.called"
exit 0
EOF
  cat >"$work/module/bin/taskctl" <<'EOF'
#!/bin/sh
printf 'tasks\n' >>"$MODULES_MAGISK_DATA_DIR/../calls.log"
: >"$MODULES_MAGISK_DATA_DIR/tasks.called"
exit 0
EOF
  cat >"$work/module/bin/mmctl" <<'EOF'
#!/bin/sh
exit 0
EOF
  chmod +x "$work/module/bin/mmctl"
  NSS_DATA_DIR="$work/data/notifications" NSS_MMCTL_BIN="$work/module/bin/mmctl" \
    MODULES_MAGISK_DATA_DIR="$work/data" sh "$work/module/uninstall.sh" >/dev/null 2>&1
  has 'uninstall calls hostsctl' 'hosts' "$(cat "$work/calls.log" 2>/dev/null)"
  has 'uninstall calls taskctl' 'tasks' "$(cat "$work/calls.log" 2>/dev/null)"
  check "$label hostsctl ran before data removal" 0 "$([ -f "$work/data/hosts.called" ] && echo 1 || echo 0)"
  check "$label taskctl ran before data removal" 0 "$([ -f "$work/data/tasks.called" ] && echo 1 || echo 0)"
}

run_uninstall uninstall_fail 1
check 'uninstall keeps dns on failed restore' 1 "$([ -f "$TMP/uninstall_fail/data/dns/state" ] && echo 1 || echo 0)"
check 'uninstall drops other data on failed restore' 0 "$([ -d "$TMP/uninstall_fail/data/hosts" ] && echo 1 || echo 0)"
check 'uninstall drops notifications on failed restore' 0 "$([ -d "$TMP/uninstall_fail/data/notifications" ] && echo 1 || echo 0)"
check 'uninstall drops tasks on failed restore' 0 "$([ -d "$TMP/uninstall_fail/data/tasks" ] && echo 1 || echo 0)"

run_uninstall uninstall_ok 0
check 'uninstall removes data dir on success' 0 "$([ -d "$TMP/uninstall_ok/data" ] && echo 1 || echo 0)"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
