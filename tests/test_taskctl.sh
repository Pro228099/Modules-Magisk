#!/bin/sh
# Tests for taskctl: PSS grouping, process details, uptime, protection, actions.
set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/bin/taskctl
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

BIN=$TMP/bin
PROC=$TMP/proc
FIX=$TMP/fix
mkdir -p "$BIN" "$PROC" "$FIX"

# --- fake /proc ---
mk_proc() {
  pid=$1; name=$2; uid=$3; adj=$4; pages=$5; start=$6
  mkdir -p "$PROC/$pid"
  printf 'Uid:\t%s\t%s\t%s\t%s\n' "$uid" "$uid" "$uid" "$uid" >"$PROC/$pid/status"
  printf '%s\n' "$adj" >"$PROC/$pid/oom_score_adj"
  printf '100 %s 0 0 0 0 0\n' "$pages" >"$PROC/$pid/statm"
  printf '%s (%s) S 1 %s %s 0 -1 4194560 0 0 0 0 0 0 0 0 20 0 1 0 %s 0 0\n' \
    "$pid" "$name" "$pid" "$pid" "$start" >"$PROC/$pid/stat"
  printf '%s\000' "$name" >"$PROC/$pid/cmdline"
  printf '%s\n' "$name" >"$PROC/$pid/comm"
}

mk_proc 100 com.app 10100 -800 10 1000
mk_proc 101 com.app:remote 10100 100 20 2000
mk_proc 200 com.android.systemui 1000 -900 5 3000
mk_proc 300 com.other 10200 900 5 4000

printf '10000.00 0.00\n' >"$FIX/uptime"

cat >"$FIX/meminfo.txt" <<'EOF'
Total PSS by process:
    100,000K: com.app (pid 100 / activities)
     50,000K: com.app:remote (pid 101 / service)
     20,000K: com.android.systemui (pid 200 / activities)
     10,000K: com.other (pid 300 / service)
Total PSS by OOM adjustment:
     90,000K: Foreground
EOF

cat >"$FIX/ps.txt" <<'EOF'
PID NAME RSS
100 com.app 40
101 com.app:remote 80
200 com.android.systemui 20
300 com.other 20
EOF

cat >"$BIN/dumpsys" <<'EOF'
#!/bin/sh
if [ "$1" = meminfo ] && [ $# -eq 1 ]; then cat "$TASK_TEST_FIX/meminfo.txt"; exit 0; fi
if [ "$1" = meminfo ] && [ $# -eq 2 ]; then exit 0; fi
if [ "$1" = jobscheduler ]; then
  printf 'JOB #u0a101/1: com.other/.JobService\n'
  printf 'JOB #u0a123/1: u0a123/.GhostService\n'
  printf 'JOB #0/1: android/.GhostService\n'
  exit 0
fi
if [ "$1" = alarm ]; then
  printf 'RTC_WAKEUP #0: Alarm{... com.cached/.AlarmReceiver}\n'
  printf 'RTC #1: Alarm{... 1000/.GhostReceiver}\n'
  exit 0
fi
exit 1
EOF
cat >"$BIN/false" <<'EOF'
#!/bin/sh
exit 1
EOF
cat >"$BIN/ps" <<'EOF'
#!/bin/sh
case "$*" in
  *"PID,UID"*) printf 'PID UID\n100 10100\n101 10100\n200 1000\n300 10200\n' ;;
  *) cat "$TASK_TEST_FIX/ps.txt" ;;
esac
EOF
cat >"$BIN/cmd" <<'EOF'
#!/bin/sh
if [ "$1" = package ] && [ "$2" = query-receivers ]; then
  case "$*" in
    *BOOT_COMPLETED*) printf 'com.app/.BootReceiver\ncom.other/.Boot\ncom.android.systemui/.BootReceiver\n' ;;
    *LOCKED_BOOT_COMPLETED*) printf 'com.app/.LockedBoot\n' ;;
  esac
  exit 0
fi
if [ "$1" = appops ]; then
  if [ "$2" = get ]; then
    case "$4" in
      START_FOREGROUND) printf 'START_FOREGROUND: allow\n' ;;
      *) printf 'RUN_ANY_IN_BACKGROUND: %s\n' "$(cat "$TASK_TEST_FIX/appop.mode" 2>/dev/null || echo allow)" ;;
    esac
    exit 0
  fi
  if [ "$2" = set ]; then
    if [ "$4" = RUN_ANY_IN_BACKGROUND ]; then
      printf '%s\n' "$5" >"$TASK_TEST_FIX/appop.mode"
    fi
    printf '%s\n' "$*" >>"$TASK_TEST_FIX/cmd.log"
    exit 0
  fi
fi
if [ "$1" = deviceidle ] && [ "$2" = whitelist ]; then
  if [ -z "${3:-}" ]; then
    cat "$TASK_TEST_FIX/allowlist.txt" 2>/dev/null
    exit 0
  fi
  mode=user
  arg=$3
  if [ "$3" = "-s" ]; then
    mode=system
    arg=${4:-}
  fi
  case "$arg" in
    +*)
      pkg=${arg#+}
      grep -v ",$pkg$" "$TASK_TEST_FIX/allowlist.txt" >"$TASK_TEST_FIX/allowlist.tmp" 2>/dev/null || :
      printf '%s,%s\n' "$mode" "$pkg" >>"$TASK_TEST_FIX/allowlist.tmp"
      mv "$TASK_TEST_FIX/allowlist.tmp" "$TASK_TEST_FIX/allowlist.txt"
      ;;
    -*)
      pkg=${arg#-}
      grep -v "^user,$pkg$" "$TASK_TEST_FIX/allowlist.txt" >"$TASK_TEST_FIX/allowlist.tmp" 2>/dev/null || :
      mv "$TASK_TEST_FIX/allowlist.tmp" "$TASK_TEST_FIX/allowlist.txt"
      ;;
  esac
  printf '%s\n' "$*" >>"$TASK_TEST_FIX/cmd.log"
  exit 0
fi
exit 0
EOF
cat >"$BIN/am" <<'EOF'
#!/bin/sh
if [ "$1" = get-standby-bucket ]; then
  printf 'active\n'
  exit 0
fi
printf '%s\n' "$*" >>"$TASK_TEST_FIX/am.log"
EOF
cat >"$BIN/monkey" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$TASK_TEST_FIX/monkey.log"
EOF
cat >"$BIN/kill" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$TASK_TEST_FIX/kill.log"
EOF
cat >"$BIN/pm" <<'EOF'
#!/bin/sh
if [ "$1" = list ] && [ "$2" = packages ] && [ "$3" = -s ]; then
  printf 'package:com.android.systemui\npackage:com.other.system\npackage:com.android.bluetooth\n'
elif [ "$1" = list ] && [ "$2" = packages ] && [ "$3" = -d ]; then
  printf 'package:com.other.system\n'
elif [ "$1" = disable-user ] || [ "$1" = enable ] || [ "$1" = disable ]; then
  printf '%s\n' "$*" >>"$TASK_TEST_FIX/pm.log"
fi
exit 0
EOF
chmod +x "$BIN"/*

export TMPDIR="$TMP"
export TASK_TEST_FIX="$FIX"
export TASK_PROC_DIR="$PROC"
export TASK_UPTIME_FILE="$FIX/uptime"
export TASK_MEMINFO_BIN="$BIN/dumpsys"
export TASK_PS_BIN="$BIN/ps"
export TASK_AM_BIN="$BIN/am"
export TASK_MONKEY_BIN="$BIN/monkey"
export TASK_KILL_BIN="$BIN/kill"
export TASK_HZ=100
export TASK_PROTECTED="android com.android.systemui com.android.bluetooth"
export TASK_PM_BIN="$BIN/pm"
export TASK_DATA_DIR="$TMP/tasks"
export TASK_CMD_BIN="$BIN/cmd"
printf 'allow\n' >"$FIX/appop.mode"
printf 'system,com.other,10304\n' >"$FIX/allowlist.txt"
export TASK_DUMPSYS_BIN="$BIN/dumpsys"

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
hasnt() {
  desc=$1
  needle=$2
  hay=$3
  case "$hay" in
    *"$needle"*) fail=$((fail + 1)); printf 'FAIL %s: unexpected [%s]\n' "$desc" "$needle" ;;
    *) pass=$((pass + 1)); printf 'PASS %s\n' "$desc" ;;
  esac
}

out=$(sh "$CTL" list 2>&1)
has 'list: com.app grouped' 'A|com.app|150000|2|1|foreground|0|100|pss' "$out"
has 'list: systemui protected' 'A|com.android.systemui|20000|1|0|foreground|1|200|pss' "$out"
has 'list: com.other service' 'A|com.other|10000|1|1|service|0|300|pss' "$out"
has 'list: process line' 'Q|com.app|100|com.app|100000|40|-800|9990|foreground|10100' "$out"

out=$(sh "$CTL" details com.app 2>&1)
has 'details: app summary' 'A|com.app|150000|2|1|foreground|0|100' "$out"
has 'details: process pss/rss/adj/uptime' 'P|100|com.app|100000|40|-800|9990|foreground|10100' "$out"
has 'details: remote process' 'P|101|com.app:remote|50000|80|100|9980|service|10100' "$out"

check 'force-stop ok' 'ok' "$(sh "$CTL" force-stop com.app 2>&1)"
has 'force-stop called am' 'force-stop com.app' "$(cat "$FIX/am.log" 2>/dev/null)"
if sh "$CTL" force-stop com.android.systemui >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL protected force-stop accepted\n'
else
  pass=$((pass + 1)); printf 'PASS protected force-stop refused\n'
fi

check 'kill user process' 'ok' "$(sh "$CTL" kill 100 2>&1)"
has 'kill called' '-9 100' "$(cat "$FIX/kill.log" 2>/dev/null)"
if sh "$CTL" kill 200 >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL system kill accepted\n'
else
  pass=$((pass + 1)); printf 'PASS system kill refused\n'
fi
if sh "$CTL" kill 300 >/dev/null 2>&1; then
  pass=$((pass + 1)); printf 'PASS user background kill accepted\n'
else
  fail=$((fail + 1)); printf 'FAIL user background kill refused\n'
fi

check 'open ok' 'ok' "$(sh "$CTL" open com.app 2>&1)"
has 'open called monkey' '-p com.app' "$(cat "$FIX/monkey.log" 2>/dev/null)"
check 'appinfo ok' 'ok' "$(sh "$CTL" appinfo com.app 2>&1)"
has 'appinfo called am' 'APPLICATION_DETAILS_SETTINGS' "$(cat "$FIX/am.log" 2>/dev/null)"

# Fallback to ps when dumpsys meminfo is unavailable.
out=$(TASK_MEMINFO_BIN="$BIN/false" sh "$CTL" list 2>&1)
has 'ps fallback: metric rss' 'A|com.app|120|2|1|foreground|0|100|rss' "$out"

# UID map from `ps -A -o PID,USER` must parse u<user>_a<app> and u<user>_i<app>.
USERPROC=$TMP/procuser
cp -R "$PROC" "$USERPROC"
printf 'Uid:\t99999\t99999\t99999\t99999\n' >"$USERPROC/100/status"
printf 'Uid:\t99999\t99999\t99999\t99999\n' >"$USERPROC/101/status"
cat >"$BIN/psuser" <<'EOF'
#!/bin/sh
case "$*" in
  *"PID,UID"*) printf 'PID UID\n' ;;
  *"PID,USER"*) printf 'PID USER\n100 u0_a123\n101 u0_i5\n200 root\n300 system\n' ;;
  *) cat "$TASK_TEST_FIX/ps.txt" ;;
esac
EOF
chmod +x "$BIN/psuser"
out=$(TASK_PS_BIN="$BIN/psuser" TASK_PROC_DIR="$USERPROC" sh "$CTL" list 2>&1)
has 'uid map u0_a123' '|10123' "$out"
has 'uid map u0_i5' '|90005' "$out"
hasnt 'uid map avoids proc fallback' '99999' "$out"

# --- debloat ---
out=$(sh "$CTL" packages 2>&1)
has 'packages: protected systemui' 'P|com.android.systemui|1|0|1' "$out"
has 'packages: disabled system app' 'P|com.other.system|1|1|0' "$out"
has 'packages: protected bluetooth' 'P|com.android.bluetooth|1|0|1' "$out"

check 'disable system app' 'ok' "$(sh "$CTL" disable com.other.system 2>&1)"
has 'disable called pm' 'disable-user --user 0 com.other.system' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'disable backed up' 'com.other.system' "$(cat "$TMP/tasks/debloat.bak" 2>/dev/null)"
if sh "$CTL" disable com.android.systemui >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL protected disable accepted\n'
else
  pass=$((pass + 1)); printf 'PASS protected disable refused\n'
fi

check 'enable system app' 'ok' "$(sh "$CTL" enable com.other.system 2>&1)"
has 'enable called pm' 'enable com.other.system' "$(cat "$FIX/pm.log" 2>/dev/null)"
check 'backup cleared after enable' '' "$(cat "$TMP/tasks/debloat.bak" 2>/dev/null)"

sh "$CTL" disable com.other.system >/dev/null 2>&1
check 'restore debloat' 'ok' "$(sh "$CTL" restore-debloat 2>&1)"
has 'restore calls enable' 'enable com.other.system' "$(cat "$FIX/pm.log" 2>/dev/null)"
check 'backup cleared after restore' '' "$(cat "$TMP/tasks/debloat.bak" 2>/dev/null)"

# --- autostart ---
out=$(sh "$CTL" autostart 2>&1)
has 'autostart boot app' 'P|com.app|1|0|0|0|0|0|0' "$out"
has 'autostart job' 'P|com.other|1|1|0|0|0|1|0' "$out"
has 'autostart alarm' 'P|com.cached|0|0|1|0|0|0|0' "$out"
has 'autostart protected systemui' 'P|com.android.systemui|1|0|0|0|0|0|1' "$out"
has 'autostart keeps android' 'P|android|0|1|0|0|0|0|1' "$out"
check 'autostart drops uid-like jobs' '' "$(printf '%s\n' "$out" | grep -E 'P\|(u0a|1000)')"
check 'autostart dedupe' '1' "$(printf '%s\n' "$out" | grep -c 'P|com.app')"
check 'allowlist uid stripped' '' "$(printf '%s\n' "$out" | grep '10304')"
has 'icons status' 'count=0' "$(sh "$CTL" icons 2>&1)"

# icon-boot.sh must drop stale *.tmp files left by a crashed AppIcons run.
ICONMOD=$TMP/iconsmod
mkdir -p "$ICONMOD/bin" "$ICONMOD/webroot/icons" "$TMP/ibbin"
cp "$ROOT/module/bin/icon-boot.sh" "$ICONMOD/bin/icon-boot.sh"
: >"$ICONMOD/bin/appicons.dex"
: >"$ICONMOD/webroot/icons/stale.tmp"
: >"$ICONMOD/webroot/icons/fresh.tmp"
touch -d '2 hours ago' "$ICONMOD/webroot/icons/stale.tmp" 2>/dev/null || true
printf '#!/bin/sh\nexit 0\n' >"$TMP/ibbin/app_process"
printf '#!/bin/sh\nprintf "1\\n"\n' >"$TMP/ibbin/getprop"
chmod +x "$TMP/ibbin/app_process" "$TMP/ibbin/getprop"
PATH="$TMP/ibbin:$PATH" sh "$ICONMOD/bin/icon-boot.sh" --now >/dev/null 2>&1
check 'icon-boot removes stale tmp' 0 "$([ -f "$ICONMOD/webroot/icons/stale.tmp" ] && echo 1 || echo 0)"
check 'icon-boot keeps fresh tmp' 1 "$([ -f "$ICONMOD/webroot/icons/fresh.tmp" ] && echo 1 || echo 0)"

# A lock left by a previous boot is broken even if its pid was reused.
mkdir -p "$ICONMOD/webroot/icons/.lock"
printf '%s\n' "$$" >"$ICONMOD/webroot/icons/.lock/pid"
printf 'old-boot\n' >"$ICONMOD/webroot/icons/.lock/boot_id"
printf 'new-boot\n' >"$TMP/boot_current"
rm -f "$ICONMOD/webroot/icons/.last"
MM_BOOT_ID_FILE="$TMP/boot_current" PATH="$TMP/ibbin:$PATH" sh "$ICONMOD/bin/icon-boot.sh" --now >/dev/null 2>&1
check 'icon-boot breaks stale boot lock' 0 "$([ -d "$ICONMOD/webroot/icons/.lock" ] && echo 1 || echo 0)"
check 'icon-boot writes marker after success' 1 "$([ -f "$ICONMOD/webroot/icons/.last" ] && echo 1 || echo 0)"

# A failed extraction must not start the 10-minute cooldown.
mkdir -p "$TMP/ibbin-fail"
printf '#!/bin/sh\nexit 1\n' >"$TMP/ibbin-fail/app_process"
printf '#!/bin/sh\nprintf "1\\n"\n' >"$TMP/ibbin-fail/getprop"
chmod +x "$TMP/ibbin-fail/app_process" "$TMP/ibbin-fail/getprop"
rm -f "$ICONMOD/webroot/icons/.last"
PATH="$TMP/ibbin-fail:$PATH" sh "$ICONMOD/bin/icon-boot.sh" --now >/dev/null 2>&1
check 'icon-boot failed run writes no marker' 0 "$([ -f "$ICONMOD/webroot/icons/.last" ] && echo 1 || echo 0)"

# Protected packages must be refused by both disable commands and never touch pm.
: >"$FIX/pm.log"
if sh "$CTL" autostart-disable com.android.systemui >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL protected autostart-disable accepted\n'
else
  pass=$((pass + 1)); printf 'PASS protected autostart-disable refused\n'
fi
if sh "$CTL" autostart-disable-full com.android.systemui >/dev/null 2>&1; then
  fail=$((fail + 1)); printf 'FAIL protected autostart-disable-full accepted\n'
else
  pass=$((pass + 1)); printf 'PASS protected autostart-disable-full refused\n'
fi
check 'protected autostart wrote no pm' '' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'protected autostart still enabled' 'P|com.android.systemui|1|0|0|0|0|0|1' "$(sh "$CTL" autostart 2>&1)"

check 'autostart disable' 'ok' "$(sh "$CTL" autostart-disable com.other 2>&1)"
has 'appops set ignore' 'appops set com.other RUN_ANY_IN_BACKGROUND ignore' "$(cat "$FIX/cmd.log" 2>/dev/null)"
has 'boot receiver disabled' 'disable --user 0 com.other/.Boot' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'force-stop' 'force-stop com.other' "$(cat "$FIX/am.log" 2>/dev/null)"
has 'start foreground blocked' 'appops set com.other START_FOREGROUND ignore' "$(cat "$FIX/cmd.log" 2>/dev/null)"
has 'standby restricted' 'set-standby-bucket com.other restricted' "$(cat "$FIX/am.log" 2>/dev/null)"
has 'whitelist removed' 'deviceidle whitelist -com.other' "$(cat "$FIX/cmd.log" 2>/dev/null)"
has 'autostart disabled flag' 'P|com.other|1|1|0|1|0|1|0' "$(sh "$CTL" autostart 2>&1)"
check 'autostart enable' 'ok' "$(sh "$CTL" autostart-enable com.other 2>&1)"
has 'appops restored allow' 'appops set com.other RUN_ANY_IN_BACKGROUND allow' "$(cat "$FIX/cmd.log" 2>/dev/null)"
has 'boot receiver enabled' 'enable --user 0 com.other/.Boot' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'autostart enabled flag' 'P|com.other|1|1|0|0|0|1|0' "$(sh "$CTL" autostart 2>&1)"

check 'autostart full disable' 'ok' "$(sh "$CTL" autostart-disable-full com.other 2>&1)"
has 'pm disable-user' 'disable-user --user 0 com.other' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'full disable backs up debloat' 'com.other' "$(cat "$TMP/tasks/debloat.bak" 2>/dev/null)"
has 'autostart full disabled flag' 'P|com.other|1|1|0|1|0|1|0' "$(sh "$CTL" autostart 2>&1)"
# restore-debloat must also re-enable apps disabled from the Autostart tab.
: >"$FIX/pm.log"
check 'restore debloat covers autostart full' 'ok' "$(sh "$CTL" restore-debloat 2>&1)"
has 'restore debloat enables autostart full pkg' 'enable com.other' "$(cat "$FIX/pm.log" 2>/dev/null)"
check 'autostart full enable' 'ok' "$(sh "$CTL" autostart-enable com.other 2>&1)"
has 'pm enable package' 'enable --user 0 com.other' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'autostart full enabled flag' 'P|com.other|1|1|0|0|0|1|0' "$(sh "$CTL" autostart 2>&1)"

# --- restore-all: debloat backup + every autostart backup in one shot ---
printf 'com.other.system\n' >"$TMP/tasks/debloat.bak"
printf 'com.other\n' >"$TMP/tasks/autostart.full"
printf 'com.app|allow\n' >"$TMP/tasks/autostart.appops"
printf 'com.app|com.app/.BootReceiver\n' >"$TMP/tasks/autostart.components"
printf 'com.app|allow|active|0\n' >"$TMP/tasks/autostart.extra"
: >"$FIX/pm.log"
: >"$FIX/cmd.log"
check 'restore-all ok' 'ok' "$(sh "$CTL" restore-all 2>&1)"
has 'restore-all enables debloat pkg' 'enable com.other.system' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'restore-all enables full pkg' 'enable --user 0 com.other' "$(cat "$FIX/pm.log" 2>/dev/null)"
has 'restore-all restores appop' 'appops set com.app RUN_ANY_IN_BACKGROUND allow' "$(cat "$FIX/cmd.log" 2>/dev/null)"
has 'restore-all re-enables component' 'enable --user 0 com.app/.BootReceiver' "$(cat "$FIX/pm.log" 2>/dev/null)"
check 'restore-all clears debloat backup' '' "$(cat "$TMP/tasks/debloat.bak" 2>/dev/null)"
check 'restore-all clears full backup' '' "$(cat "$TMP/tasks/autostart.full" 2>/dev/null)"
check 'restore-all clears appops backup' '' "$(cat "$TMP/tasks/autostart.appops" 2>/dev/null)"
check 'restore-all clears components backup' '' "$(cat "$TMP/tasks/autostart.components" 2>/dev/null)"
check 'restore-all clears extra backup' '' "$(cat "$TMP/tasks/autostart.extra" 2>/dev/null)"

# --- action.sh reports the Tasks subsystem too ---
ACTMOD=$TMP/actmod
mkdir -p "$ACTMOD/bin"
cp "$ROOT/module/action.sh" "$ACTMOD/action.sh"
printf 'version=v-test\n' >"$ACTMOD/module.prop"
for stub in hostsctl notif-ctl.sh btctl zramctl; do
  printf '#!/bin/sh\nexit 0\n' >"$ACTMOD/bin/$stub"
done
printf '#!/bin/sh\nprintf "taskctl-%%s\\n" "$*"\n' >"$ACTMOD/bin/taskctl"
chmod +x "$ACTMOD/bin/"*
out=$(sh "$ACTMOD/action.sh" 2>&1)
has 'action shows Tasks section' '== Tasks ==' "$out"
has 'action calls taskctl version' 'taskctl-version' "$out"
has 'action calls taskctl icons' 'taskctl-icons' "$out"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
