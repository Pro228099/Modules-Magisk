#!/bin/sh

set -u

ROOT=$(cd -- "$(dirname -- "$0")/.." && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

export NSS_DATA_DIR="$TMP/data"
export NSS_CONFIG="$NSS_DATA_DIR/config"
export NSS_STATE="$NSS_DATA_DIR/state"
export NSS_BASELINE="$NSS_DATA_DIR/baseline"
export NSS_RINGER_CACHE="$NSS_DATA_DIR/ringer.cache"
export NSS_LOG="$NSS_DATA_DIR/test.log"
export NSS_LOCK="$NSS_DATA_DIR/lock.flock"
export NSS_CMD_LOG="$TMP/cmd.log"
export NSS_DRY_RUN=1

. "$ROOT/module/bin/notif-lib.sh"
nss_init_dirs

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

write_config() {
  mkdir -p "$NSS_DATA_DIR"
  printf '%s\n' "$@" >"$NSS_CONFIG"
}

reset_env() {
  rm -f "$NSS_STATE" "$NSS_BASELINE" "$NSS_CMD_LOG" "$NSS_LOG"
  NSS_TEST_DND=0
  NSS_TEST_RINGER=2
  NSS_TEST_WEEKDAY=1
  NSS_TEST_NOW_MIN=600
}

cmd_lines() {
  if [ -f "$NSS_CMD_LOG" ]; then
    wc -l <"$NSS_CMD_LOG" | tr -d ' '
  else
    printf '0\n'
  fi
}

cmd_last() {
  if [ -f "$NSS_CMD_LOG" ]; then
    tail -n "$1" "$NSS_CMD_LOG" | tr '\n' ' ' | sed 's/ *$//'
  else
    printf '\n'
  fi
}

cmd_ringer_lines() {
  if [ -f "$NSS_CMD_LOG" ]; then
    grep -c '^ringer=' "$NSS_CMD_LOG"
  else
    printf '0\n'
  fi
}

state_has_active() {
  if [ -f "$NSS_STATE" ] && grep -q '^active=1$' "$NSS_STATE"; then
    printf '1\n'
  else
    printf '0\n'
  fi
}

# 1. Simple interval, start inclusive.
reset_env
write_config 'rule=1|1,2,3,4,5|09:00|17:00|2|1'
NSS_TEST_NOW_MIN=600
nss_scan
check 'simple interval active' '1' "$active_count"
check 'simple interval dnd' '2' "$desired_dnd"
check 'simple interval ringer' '1' "$desired_ringer"

# 2. Start is inclusive, end is exclusive.
NSS_TEST_NOW_MIN=540
nss_scan
check 'start inclusive' '1' "$active_count"
NSS_TEST_NOW_MIN=1020
nss_scan
check 'end exclusive' '0' "$active_count"
NSS_TEST_NOW_MIN=539
nss_scan
check 'before start inactive' '0' "$active_count"

# 3. Overnight interval.
reset_env
write_config 'rule=1|1|23:00|07:00|2|1'
NSS_TEST_WEEKDAY=1
NSS_TEST_NOW_MIN=1410
nss_scan
check 'overnight before midnight' '1' "$active_count"
NSS_TEST_WEEKDAY=2
NSS_TEST_NOW_MIN=360
nss_scan
check 'overnight after midnight' '1' "$active_count"
NSS_TEST_NOW_MIN=480
nss_scan
check 'overnight after end' '0' "$active_count"
NSS_TEST_WEEKDAY=1
NSS_TEST_NOW_MIN=1320
nss_scan
check 'overnight before start' '0' "$active_count"

# 4. Disabled rule is ignored.
reset_env
write_config 'rule=0|1,2,3,4,5|09:00|17:00|2|1'
nss_scan
check 'disabled rule inactive' '0' "$active_count"
check 'disabled rule counted total' '1' "$rules_total"
check 'disabled rule not enabled' '0' "$rules_enabled"

# 5. Union of overlapping rules.
reset_env
write_config \
  'rule=1|1|09:00|17:00|1|1' \
  'rule=1|1|10:00|16:00|2|2'
NSS_TEST_NOW_MIN=660
nss_scan
check 'union dnd strongest' '2' "$desired_dnd"
check 'union ringer strongest' '1' "$desired_ringer"

# 6. Alarms vs priority, and none vs alarms.
reset_env
write_config \
  'rule=1|1|09:00|17:00|3|0' \
  'rule=1|1|10:00|16:00|1|0'
NSS_TEST_NOW_MIN=660
nss_scan
check 'alarms beats priority' '3' "$desired_dnd"
reset_env
write_config \
  'rule=1|1|09:00|17:00|3|0' \
  'rule=1|1|10:00|16:00|2|0'
NSS_TEST_NOW_MIN=660
nss_scan
check 'none beats alarms' '2' "$desired_dnd"

# 7. Invalid rules are ignored.
reset_env
write_config \
  'rule=1|1|25:00|17:00|2|1' \
  'rule=1|1|09:00|17:00|9|1' \
  'rule=1|1|09:00|17:00|2|9' \
  'rule=1|1|09:00'
NSS_TEST_NOW_MIN=600
nss_scan
check 'invalid rules inactive' '0' "$active_count"
check 'invalid rules total' '4' "$rules_total"

# 8. Tick saves, applies once, and restores.
reset_env
write_config 'rule=1|1|09:00|17:00|2|1'
NSS_TEST_NOW_MIN=600
nss_tick
check 'tick applies dnd' '2' "$NSS_TEST_DND"
check 'tick leaves ringer to dnd' '2' "$NSS_TEST_RINGER"
check 'tick writes state' '1' "$(state_has_active)"
check 'tick saved dnd' '0' "$(sed -n 's/^saved_dnd=//p' "$NSS_STATE")"
check 'tick saved ringer' '2' "$(sed -n 's/^saved_ringer=//p' "$NSS_STATE")"
check 'tick command count' '1' "$(cmd_lines)"
nss_tick
check 'tick does not duplicate' '1' "$(cmd_lines)"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'tick restores dnd' '0' "$NSS_TEST_DND"
check 'tick keeps ringer' '2' "$NSS_TEST_RINGER"
check 'tick removes state' '0' "$([ -f "$NSS_STATE" ] && printf '1' || printf '0')"
check 'restore command count' '3' "$(cmd_lines)"
check 'restore last command' 'dnd=0' "$(cmd_last 1)"

# 9. restore=0 turns the modes off instead of restoring the old values.
reset_env
write_config \
  'restore=0' \
  'rule=1|1|09:00|17:00|2|1'
NSS_TEST_DND=1
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore=0 applies dnd' '2' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore=0 off dnd' '0' "$NSS_TEST_DND"
check 'restore=0 normal ringer' '2' "$NSS_TEST_RINGER"

# 10. restore=1 returns the exact saved values.
reset_env
write_config 'rule=1|1|09:00|17:00|2|1'
NSS_TEST_DND=1
NSS_TEST_RINGER=1
NSS_TEST_NOW_MIN=600
nss_tick
NSS_TEST_NOW_MIN=1200
nss_tick
check 'exact restore dnd' '1' "$NSS_TEST_DND"
check 'exact restore ringer' '1' "$NSS_TEST_RINGER"

# 10a. restore_mode=vibrate turns DND off and returns the ringer to vibrate.
reset_env
write_config 'restore=1' 'restore_mode=vibrate' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=1
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore vibrate applies dnd' '2' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore vibrate ends in vibrate' '1' "$NSS_TEST_RINGER"
check 'restore vibrate turns dnd off' '0' "$NSS_TEST_DND"
check 'restore vibrate removes state' '0' "$([ -f "$NSS_STATE" ] && printf '1' || printf '0')"

# 10a2. restore_mode=sound turns DND off and returns the ringer to normal.
reset_env
write_config 'restore=1' 'restore_mode=sound' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=1
NSS_TEST_RINGER=1
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore sound applies dnd' '2' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore sound ends with normal ringer' '2' "$NSS_TEST_RINGER"
check 'restore sound turns dnd off' '0' "$NSS_TEST_DND"

# 10b. restore_mode=silent returns the ringer to silent.
reset_env
write_config 'restore=1' 'restore_mode=silent' 'rule=1|1|09:00|17:00|0|3'
NSS_TEST_DND=0
NSS_TEST_RINGER=1
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore silent applies normal ringer' '2' "$NSS_TEST_RINGER"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore silent ends in silent' '0' "$NSS_TEST_RINGER"
check 'restore silent keeps dnd off' '0' "$NSS_TEST_DND"

# 10c. restore_mode=priority returns DND to priority.
reset_env
write_config 'restore=1' 'restore_mode=priority' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore priority applies dnd' '2' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore priority ends in priority' '1' "$NSS_TEST_DND"

# 10d. restore_mode=total returns DND to total silence.
reset_env
write_config 'restore=1' 'restore_mode=total' 'rule=1|1|09:00|17:00|1|0'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'restore total applies priority dnd' '1' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore total ends in total silence' '2' "$NSS_TEST_DND"

# 10e. restore_mode=baseline keeps the saved values.
reset_env
write_config 'restore=1' 'restore_mode=baseline' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=3
NSS_TEST_RINGER=1
NSS_TEST_NOW_MIN=600
nss_tick
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore baseline dnd' '3' "$NSS_TEST_DND"
check 'restore baseline ringer' '1' "$NSS_TEST_RINGER"

# 10f. restore=0 ignores restore_mode and keeps turning the modes off.
reset_env
write_config 'restore=0' 'restore_mode=vibrate' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
NSS_TEST_NOW_MIN=1200
nss_tick
check 'restore=0 ignores mode: dnd off' '0' "$NSS_TEST_DND"
check 'restore=0 ignores mode: normal ringer' '2' "$NSS_TEST_RINGER"

# 10g. status reports the configured restore mode.
reset_env
write_config 'restore=1' 'restore_mode=priority'
out=$(NSS_MODDIR="$ROOT/module" sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'status restore mode' 'priority' "$(printf '%s\n' "$out" | sed -n 's/^restore_mode=//p')"
write_config 'restore=1'
out=$(NSS_MODDIR="$ROOT/module" sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'status restore mode default' 'baseline' "$(printf '%s\n' "$out" | sed -n 's/^restore_mode=//p')"

# 10h. status reports the next transition from the test clock.
reset_env
write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|0'
out=$(NSS_TEST_NOW_MIN=600 NSS_TEST_WEEKDAY=1 NSS_MODDIR="$ROOT/module" \
  sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'status next_change_min' '420' "$(printf '%s\n' "$out" | sed -n 's/^next_change_min=//p')"
check 'status next_at' '17:00' "$(printf '%s\n' "$out" | sed -n 's/^next_at=//p')"
check 'status next_kind' 'end' "$(printf '%s\n' "$out" | sed -n 's/^next_kind=//p')"
out=$(NSS_TEST_NOW_MIN=300 NSS_TEST_WEEKDAY=1 NSS_MODDIR="$ROOT/module" \
  sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'status next start at' '09:00' "$(printf '%s\n' "$out" | sed -n 's/^next_at=//p')"
check 'status next start kind' 'start' "$(printf '%s\n' "$out" | sed -n 's/^next_kind=//p')"
write_config 'enabled=1' 'rule=0|1|09:00|17:00|2|0'
out=$(NSS_TEST_NOW_MIN=600 NSS_TEST_WEEKDAY=1 NSS_MODDIR="$ROOT/module" \
  sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'status next kind none' 'none' "$(printf '%s\n' "$out" | sed -n 's/^next_kind=//p')"
check 'status next_change_min empty' '' "$(printf '%s\n' "$out" | sed -n 's/^next_change_min=//p')"

# 11. Empty config is a no-op.
reset_env
write_config '# empty'
NSS_TEST_NOW_MIN=600
nss_tick
check 'empty config no commands' '0' "$(cmd_lines)"
check 'empty config no state' '0' "$([ -f "$NSS_STATE" ] && printf '1' || printf '0')"

# 12. Partial action: only DND is set by an active rule.
reset_env
write_config 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_NOW_MIN=600
nss_tick
check 'partial applies dnd' '2' "$NSS_TEST_DND"
check 'partial leaves ringer' '2' "$NSS_TEST_RINGER"


# 13. Command mappings for shell/service fallbacks.
check 'dnd filter off' '1' "$(nss_dnd_to_filter 0)"
check 'dnd filter priority' '2' "$(nss_dnd_to_filter 1)"
check 'dnd filter none' '3' "$(nss_dnd_to_filter 2)"
check 'dnd filter alarms' '4' "$(nss_dnd_to_filter 3)"
check 'notification tx api 26' '49' "$(nss_notification_tx_code 26)"
check 'notification tx api 29' '70' "$(nss_notification_tx_code 29)"
check 'notification tx api 33' '88' "$(nss_notification_tx_code 33)"
check 'ringer tx api 28' '18' "$(nss_ringer_tx_code 28)"
check 'ringer tx api 30' '32' "$(nss_ringer_tx_code 30)"
check 'ringer tx api 33' '35' "$(nss_ringer_tx_code 33)"
check 'ringer tx api 34' '42' "$(nss_ringer_tx_code 34)"
check 'ringer prefers dumpsys over stale settings' '2' "$( (unset NSS_TEST_RINGER; dumpsys() { echo 'Ringer mode: NORMAL'; }; settings() { echo 0; }; nss_get_ringer) )"

# 13a. Legacy 5-field rule (mode) is still understood by the scheduler.
reset_env
write_config 'rule=1|1|09:00|17:00|6'
NSS_TEST_NOW_MIN=600
nss_scan
check 'legacy mode rule active' '1' "$active_count"
check 'legacy mode dnd' '2' "$desired_dnd"
check 'legacy mode ringer' '0' "$desired_ringer"

# 13b. Removed legacy presets match the WebUI: sound -> don't change,
# alarms only -> priority.
reset_env
write_config 'rule=1|1|09:00|17:00|1'
NSS_TEST_NOW_MIN=600
nss_scan
check 'legacy sound active' '1' "$active_count"
check 'legacy sound dnd' '0' "$desired_dnd"
check 'legacy sound ringer' '0' "$desired_ringer"
reset_env
write_config 'rule=1|1|09:00|17:00|5'
NSS_TEST_NOW_MIN=600
nss_scan
check 'legacy alarms dnd' '1' "$desired_dnd"
check 'legacy alarms ringer' '0' "$desired_ringer"

# 13c. Switching from a ringer rule to a DND rule restores the ringer first.
reset_env
write_config 'rule=1|1|09:00|17:00|0|1'
NSS_TEST_NOW_MIN=600
nss_tick
check 'ringer rule sets ringer silent' '0' "$NSS_TEST_RINGER"
write_config 'rule=1|1|17:00|22:00|1|0'
NSS_TEST_NOW_MIN=1080
nss_tick
check 'dnd rule sets dnd priority' '1' "$NSS_TEST_DND"
check 'dnd rule restores ringer baseline' '2' "$NSS_TEST_RINGER"

# 13d. Switching back from DND to a ringer rule turns DND off.
write_config 'rule=1|1|22:00|23:00|0|2'
NSS_TEST_NOW_MIN=1350
nss_tick
check 'ringer rule turns dnd off' '0' "$NSS_TEST_DND"
check 'ringer rule sets vibrate' '1' "$NSS_TEST_RINGER"

# 14. Master switch: a disabled module leaves DND/ringer untouched.
reset_env
write_config 'enabled=0' 'rule=1|1|09:00|17:00|2|1'
NSS_TEST_NOW_MIN=600
check 'disabled is_enabled' '0' "$(nss_is_enabled)"
nss_tick
check 'disabled tick applies nothing' '0' "$(cmd_lines)"
check 'disabled tick leaves dnd' '0' "$NSS_TEST_DND"

# 14a. Disabling an active schedule restores the saved baseline (restore=1).
reset_env
write_config 'restore=1' 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=3
NSS_TEST_RINGER=1
NSS_TEST_NOW_MIN=600
nss_tick
check 'disable setup dnd applied' '2' "$NSS_TEST_DND"
write_config 'enabled=0' 'restore=1' 'rule=1|1|09:00|17:00|2|0'
nss_tick
check 'disable restores dnd baseline' '3' "$NSS_TEST_DND"
check 'disable restores ringer baseline' '1' "$NSS_TEST_RINGER"

# 14b. A failed restore keeps enabled=0 and returns an error (daemon retries).
reset_env
write_config 'enabled=1'
( nss_restore_all() { return 1; }; nss_set_enabled 0 ) >/dev/null 2>&1
rc=$?
check 'disable restore failure rc' '1' "$rc"
check 'disable writes enabled=0' '0' "$(sed -n 's/^enabled=//p' "$NSS_CONFIG")"

# 15. Re-enabled module applies the rule again.
write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|1'
NSS_TEST_NOW_MIN=600
check 'enabled is_enabled' '1' "$(nss_is_enabled)"
nss_tick
check 'enabled tick applies dnd' '2' "$NSS_TEST_DND"

# 16. A ringer mode (silent) turns DND off and sets the ringer.
reset_env
write_config 'rule=1|1|09:00|17:00|0|1'
NSS_TEST_DND=3
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'silent mode turns dnd off' '0' "$NSS_TEST_DND"
check 'silent mode sets ringer' '0' "$NSS_TEST_RINGER"
check 'silent dnd touched' '1' "$(sed -n 's/^dnd_touched=//p' "$NSS_STATE")"
check 'silent ringer touched' '1' "$(sed -n 's/^ringer_touched=//p' "$NSS_STATE")"
NSS_TEST_DND=2
nss_tick
check 'external dnd turned off again' '0' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'end restores dnd' '3' "$NSS_TEST_DND"
check 'end restores ringer' '2' "$NSS_TEST_RINGER"

# 17. A DND rule re-applies after an external change and restores the saved value.
reset_env
write_config 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=1
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'dnd rule applies' '2' "$NSS_TEST_DND"
check 'dnd touched' '1' "$(sed -n 's/^dnd_touched=//p' "$NSS_STATE")"
check 'ringer tracked for restore' '1' "$(sed -n 's/^ringer_touched=//p' "$NSS_STATE")"
NSS_TEST_DND=0
nss_tick
check 'external dnd re-applied' '2' "$NSS_TEST_DND"
check 'external change logged' '1' "$(grep -c 'changed externally' "$NSS_LOG")"
NSS_TEST_RINGER=0
nss_tick
NSS_TEST_NOW_MIN=1200
nss_tick
check 'dnd restored' '1' "$NSS_TEST_DND"
check 'dnd restores ringer' '2' "$NSS_TEST_RINGER"

# 18. Old separate module detection for the UI warning.
mkdir -p "$TMP/oldmod"
out=$(NSS_OLD_MODULE_DIR="$TMP/oldmod" sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'old module detected' '1' "$(printf '%s\n' "$out" | sed -n 's/^old_module=//p')"
touch "$TMP/oldmod/disable"
out=$(NSS_OLD_MODULE_DIR="$TMP/oldmod" sh "$ROOT/module/bin/notif-ctl.sh" status 2>/dev/null)
check 'disabled old module ignored' '0' "$(printf '%s\n' "$out" | sed -n 's/^old_module=//p')"

# 19. DND wins over a separate ringer action, but the ringer is restored.
reset_env
: >"$NSS_LOG"
write_config 'rule=1|1|09:00|17:00|3|2'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'dnd owns ringer: dnd applied' '3' "$NSS_TEST_DND"
check 'dnd owns ringer: ringer baseline' '2' "$NSS_TEST_RINGER"
check 'dnd owns ringer: no ringer command' '0' "$(cmd_ringer_lines)"
NSS_TEST_RINGER=0
nss_tick
check 'dnd owns ringer: ringer left to dnd' '0' "$NSS_TEST_RINGER"
check 'dnd owns ringer: no ringer command' '0' "$(cmd_ringer_lines)"
check 'dnd owns ringer: logged once' '1' "$(grep -c 'controls the ringer' "$NSS_LOG")"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'dnd owns ringer: dnd restored' '0' "$NSS_TEST_DND"
check 'dnd owns ringer: ringer restored at end' '2' "$NSS_TEST_RINGER"

# 20. Sound mode: DND off and normal ringer.
reset_env
write_config 'rule=1|1|09:00|17:00|0|3'
NSS_TEST_DND=2
NSS_TEST_RINGER=0
NSS_TEST_NOW_MIN=600
nss_tick
check 'sound mode dnd off' '0' "$NSS_TEST_DND"
check 'sound mode ringer normal' '2' "$NSS_TEST_RINGER"

# 21. Losing the state mid-schedule must not capture the applied rule state.
reset_env
write_config 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'state-loss applied dnd' '2' "$NSS_TEST_DND"
rm -f "$NSS_STATE"
nss_tick
check 'state-loss re-applies dnd' '2' "$NSS_TEST_DND"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'state-loss restores baseline dnd' '0' "$NSS_TEST_DND"
check 'state-loss restores baseline ringer' '2' "$NSS_TEST_RINGER"
check 'state-loss removes baseline' '0' "$([ -f "$NSS_BASELINE" ] && echo 1 || echo 0)"

# 22. If the rule ends before recovery, the surviving baseline is restored.
reset_env
write_config 'rule=1|1|09:00|17:00|2|0'
NSS_TEST_DND=0
NSS_TEST_RINGER=2
NSS_TEST_NOW_MIN=600
nss_tick
check 'baseline recovery applied dnd' '2' "$NSS_TEST_DND"
rm -f "$NSS_STATE"
NSS_TEST_NOW_MIN=1200
nss_tick
check 'baseline recovered dnd' '0' "$NSS_TEST_DND"
check 'baseline recovered ringer' '2' "$NSS_TEST_RINGER"
check 'baseline recovery removes file' '0' "$([ -f "$NSS_BASELINE" ] && echo 1 || echo 0)"

# 23. nss_stop_daemon stops the supervisor first, then the scheduler.
mkdir -p "$NSS_DATA_DIR"
printf '111\n' >"$NSS_DATA_DIR/supervisor.pid"
printf '222\n' >"$NSS_DATA_DIR/daemon.pid"
kill_log=$TMP/kill.log
: >"$kill_log"
(
  nss_pid_is_supervisor() { [ "$1" = 111 ]; }
  nss_pid_is_scheduler() { [ "$1" = 222 ]; }
  kill() { printf 'kill %s\n' "$*" >>"$kill_log"; }
  nss_stop_daemon
)
check 'stop_daemon kills supervisor first' 'kill 111' "$(sed -n '1p' "$kill_log")"
check 'stop_daemon kills scheduler second' 'kill 222' "$(sed -n '2p' "$kill_log")"
check 'stop_daemon clears supervisor pid' 0 "$([ -f "$NSS_DATA_DIR/supervisor.pid" ] && echo 1 || echo 0)"
check 'stop_daemon clears scheduler pid' 0 "$([ -f "$NSS_DATA_DIR/daemon.pid" ] && echo 1 || echo 0)"

# Garbage pid files are removed without killing anything.
printf 'abc\n' >"$NSS_DATA_DIR/supervisor.pid"
: >"$kill_log"
( nss_stop_daemon )
check 'stop_daemon ignores garbage pid' '' "$(cat "$kill_log")"
check 'stop_daemon removes garbage pid file' 0 "$([ -f "$NSS_DATA_DIR/supervisor.pid" ] && echo 1 || echo 0)"

# nss_has_rules gates the boot-time daemon start.
reset_env
write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|1'
check 'has_rules with a rule' 0 "$(nss_has_rules >/dev/null 2>&1; echo $?)"
write_config 'enabled=1'
check 'has_rules without rules' 1 "$(nss_has_rules >/dev/null 2>&1; echo $?)"
rm -f "$NSS_CONFIG"
check 'has_rules without config' 1 "$(nss_has_rules >/dev/null 2>&1; echo $?)"

# flock: a live holder blocks the tick with a busy message and code 3.
if [ -x "${MMCTL_BIN:-}" ]; then
  rm -rf "$NSS_LOCK" "$NSS_DATA_DIR/lock"
  reset_env
  write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|1'
  flock -F -x "$NSS_LOCK" sleep 5 &
  flock_holder=$!
  sleep 0.3
  NSS_LOCK_TRIES=2 nss_mmctl notif _tick >"$TMP/tick.out" 2>&1
  tick_rc=$?
  check 'flock live holder returns busy code' 3 "$tick_rc"
  check 'flock busy message' 1 "$(grep -c 'busy: another notifications operation' "$TMP/tick.out")"
  kill "$flock_holder" 2>/dev/null
  wait "$flock_holder" 2>/dev/null
  rm -f "$NSS_LOCK"

  # The kernel releases the lock when the holder dies, so the next acquire
  # succeeds immediately even with a single try.
  flock -F -x "$NSS_LOCK" sleep 5 &
  flock_holder=$!
  sleep 0.3
  kill -9 "$flock_holder" 2>/dev/null
  wait "$flock_holder" 2>/dev/null
  reset_env
  write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|1'
  NSS_LOCK_TRIES=1 nss_mmctl notif _tick >/dev/null 2>&1
  check 'flock released after holder death' 0 "$?"
  rm -f "$NSS_LOCK"

  # A legacy mkdir lock directory is dropped on the next acquire and never
  # recreated.
  mkdir -p "$NSS_DATA_DIR/lock"
  printf '99999999\n' >"$NSS_DATA_DIR/lock/pid"
  NSS_LOCK_TRIES=2 nss_mmctl notif _tick >/dev/null 2>&1
  check 'legacy lock dir removed' 0 "$([ -d "$NSS_DATA_DIR/lock" ] && echo 1 || echo 0)"
fi

# The shell helper still breaks a lock from a previous boot (compat layer).
printf 'boot-new\n' >"$TMP/boot_current"
rm -f "$NSS_LOCK"
mkdir -p "$NSS_LOCK"
printf '%s\n' "$$" >"$NSS_LOCK/pid"
printf 'boot-old\n' >"$NSS_LOCK/boot_id"
if ( MM_BOOT_ID_FILE="$TMP/boot_current" nss_acquire_lock ); then
  pass=$((pass + 1)); printf 'PASS shell lock breaks stale boot id\n'
else
  fail=$((fail + 1)); printf 'FAIL shell lock did not break stale boot id\n'
fi
check 'shell lock refreshed boot id' 'boot-new' "$(cat "$NSS_LOCK/boot_id" 2>/dev/null)"
nss_release_lock
check 'shell lock released after boot break' 0 "$([ -d "$NSS_LOCK" ] && echo 1 || echo 0)"

# 24. A repeated enable must replace the supervisor, not spawn a second one.
if [ -x "${MMCTL_BIN:-}" ]; then
  stub=$TMP/notif-supervisor.sh
  cat >"$stub" <<'EOF'
#!/bin/sh
printf '%s\n' "$$" >>"$NSS_DATA_DIR/supervisors"
printf '%s\n' "$$" >"$NSS_DATA_DIR/supervisor.pid"
sleep 30
EOF
  chmod +x "$stub"
  wait_pid() {
    _i=0
    while [ "$_i" -lt 40 ]; do
      _v=$(cat "$NSS_DATA_DIR/supervisor.pid" 2>/dev/null)
      if [ -n "$_v" ] && [ "$_v" != "${1:-}" ]; then
        printf '%s\n' "$_v"
        return 0
      fi
      sleep 0.1
      _i=$((_i + 1))
    done
    printf '\n'
  }
  rm -f "$NSS_DATA_DIR/supervisors" "$NSS_DATA_DIR/supervisor.pid"
  rm -rf "$NSS_LOCK"
  NSS_SUPERVISOR_BIN=$stub "$MMCTL_BIN" notif enable >/dev/null 2>&1
  first=$(wait_pid "")
  NSS_SUPERVISOR_BIN=$stub "$MMCTL_BIN" notif enable >/dev/null 2>&1
  second=$(wait_pid "$first")
  check 're-enable starts a new supervisor' 1 "$([ -n "$second" ] && [ "$first" != "$second" ] && echo 1 || echo 0)"
  sleep 1
  # A killed process can linger as a zombie (PID 1 reaping differs in
  # containers), so treat only a live, non-zombie process as a failure.
  first_state=$(sed -n 's/^State:[[:space:]]*\([A-Z]\).*/\1/p' "/proc/$first/status" 2>/dev/null)
  if [ -n "$first_state" ] && [ "$first_state" != "Z" ]; then
    fail=$((fail + 1)); printf 'FAIL previous supervisor still running after re-enable\n'
  else
    pass=$((pass + 1)); printf 'PASS previous supervisor stopped after re-enable\n'
  fi
  check 're-enable spawned exactly two supervisors' 2 "$(wc -l <"$NSS_DATA_DIR/supervisors" 2>/dev/null | tr -d ' ')"
  [ -n "$second" ] && kill "$second" 2>/dev/null
  rm -f "$NSS_DATA_DIR/supervisors" "$NSS_DATA_DIR/supervisor.pid"
fi

# 25. A command wakes a live scheduler (SIGUSR1) instead of waiting a minute.
if [ -x "${MMCTL_BIN:-}" ]; then
  daemon_stub=$TMP/notif-scheduler
  cat >"$daemon_stub" <<'EOF'
#!/bin/sh
printf '%s\n' "$$" >"$NSS_DATA_DIR/daemon.pid"
trap 'printf "wake\n" >>"$NSS_DATA_DIR/wake.log"' USR1
while :; do sleep 0.1; done
EOF
  chmod +x "$daemon_stub"
  rm -f "$NSS_DATA_DIR/wake.log" "$NSS_DATA_DIR/daemon.pid"
  reset_env
  write_config 'enabled=1' 'rule=1|1|09:00|17:00|2|0'
  "$daemon_stub" &
  stub_pid=$!
  i=0
  while [ "$i" -lt 40 ] && [ ! -s "$NSS_DATA_DIR/daemon.pid" ]; do
    sleep 0.05
    i=$((i + 1))
  done
  "$MMCTL_BIN" notif tick >/dev/null 2>&1
  i=0
  while [ "$i" -lt 40 ] && [ ! -s "$NSS_DATA_DIR/wake.log" ]; do
    sleep 0.05
    i=$((i + 1))
  done
  check 'tick wakes the scheduler' 'wake' "$(cat "$NSS_DATA_DIR/wake.log" 2>/dev/null)"
  kill "$stub_pid" 2>/dev/null
  wait "$stub_pid" 2>/dev/null
  rm -f "$NSS_DATA_DIR/daemon.pid" "$NSS_DATA_DIR/wake.log"

  # set-enabled starts the daemon and wakes it so the new config applies now.
  supervisor_stub=$TMP/notif-scheduler-stub
  cat >"$supervisor_stub" <<'EOF'
#!/bin/sh
printf '%s\n' "$$" >"$NSS_DATA_DIR/daemon.pid"
trap 'printf "wake\n" >>"$NSS_DATA_DIR/wake.log"' USR1
while :; do sleep 0.1; done
EOF
  chmod +x "$supervisor_stub"
  write_config 'enabled=0' 'rule=1|1|09:00|17:00|2|0'
  NSS_SUPERVISOR_BIN="$supervisor_stub" "$MMCTL_BIN" notif set-enabled 1 >/dev/null 2>&1
  i=0
  while [ "$i" -lt 60 ] && [ ! -s "$NSS_DATA_DIR/wake.log" ]; do
    sleep 0.05
    i=$((i + 1))
  done
  check 'set-enabled wakes the scheduler' 'wake' "$(cat "$NSS_DATA_DIR/wake.log" 2>/dev/null)"
  new_pid=$(cat "$NSS_DATA_DIR/daemon.pid" 2>/dev/null)
  case "$new_pid" in ''|*[!0-9]*) ;; *) kill "$new_pid" 2>/dev/null ;; esac
  rm -f "$NSS_DATA_DIR/daemon.pid" "$NSS_DATA_DIR/wake.log"
fi

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
