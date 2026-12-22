# Shared shell library for the Notifications Scheduler module.
# Sourced by ctl.sh, scheduler.sh, service.sh and uninstall.sh.

NSS_DATA_DIR=${NSS_DATA_DIR:-/data/adb/modules_magisk/notifications}
NSS_CONFIG=${NSS_CONFIG:-$NSS_DATA_DIR/config}
NSS_STATE=${NSS_STATE:-$NSS_DATA_DIR/state}
NSS_BASELINE=${NSS_BASELINE:-$NSS_DATA_DIR/baseline}
NSS_RINGER_CACHE=${NSS_RINGER_CACHE:-$NSS_DATA_DIR/ringer.cache}
NSS_LOG=${NSS_LOG:-$NSS_DATA_DIR/scheduler.log}
NSS_LOCK=${NSS_LOCK:-$NSS_DATA_DIR/lock}
NSS_CR=$(printf '\r')
set -f

nss_init_dirs() {
  [ -d "$NSS_DATA_DIR" ] || mkdir -p "$NSS_DATA_DIR" 2>/dev/null
  chmod 700 "$NSS_DATA_DIR" 2>/dev/null
}

nss_log() {
  [ -n "$NSS_LOG" ] || return 0
  nss_init_dirs
  printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*" >>"$NSS_LOG" 2>/dev/null
  size=$(wc -c <"$NSS_LOG" 2>/dev/null | tr -d ' ')
  case "$size" in ''|*[!0-9]*) size=0;; esac
  if [ "$size" -gt 65536 ]; then
    tail -c 32768 "$NSS_LOG" >"$NSS_LOG.tmp" 2>/dev/null && mv "$NSS_LOG.tmp" "$NSS_LOG" 2>/dev/null
  fi
}

nss_api() {
  if [ -z "${NSS_API_CACHE:-}" ]; then
    NSS_API_CACHE=$(getprop ro.build.version.sdk 2>/dev/null)
    case "$NSS_API_CACHE" in ''|*[!0-9]*) NSS_API_CACHE=0;; esac
  fi
  printf '%s\n' "$NSS_API_CACHE"
}

nss_version() {
  if [ -n "${NSS_MODDIR:-}" ] && [ -f "$NSS_MODDIR/module.prop" ]; then
    while IFS='=' read -r key value; do
      if [ "$key" = version ]; then
        printf '%s\n' "$value"
        return 0
      fi
    done <"$NSS_MODDIR/module.prop"
  fi
  printf 'unknown\n'
}

nss_parse_time() {
  case "$1" in
    [0-9][0-9]:[0-9][0-9]) ;;
    *) return 1 ;;
  esac
  hh=${1%%:*}
  mm=${1#*:}
  hh=${hh#0}
  [ -z "$hh" ] && hh=0
  mm=${mm#0}
  [ -z "$mm" ] && mm=0
  [ "$hh" -ge 0 ] && [ "$hh" -le 23 ] || return 1
  [ "$mm" -ge 0 ] && [ "$mm" -le 59 ] || return 1
  parsed_min=$((hh * 60 + mm))
  return 0
}

nss_load_time() {
  if [ -n "${NSS_TEST_NOW_MIN:-}" ] && [ -n "${NSS_TEST_WEEKDAY:-}" ]; then
    now_min=$NSS_TEST_NOW_MIN
    weekday=$NSS_TEST_WEEKDAY
    now_iso=$(date '+%Y-%m-%dT%H:%M:%S' 2>/dev/null)
  else
    # shellcheck disable=SC2046
    set -- $(date '+%w %H %M %Y-%m-%dT%H:%M:%S' 2>/dev/null)
    w=${1:-1}
    hh=${2:-00}
    mm=${3:-00}
    now_iso=${4:-}
    if [ -n "${NSS_TEST_NOW_MIN:-}" ]; then
      now_min=$NSS_TEST_NOW_MIN
    else
      hh=${hh#0}
      [ -z "$hh" ] && hh=0
      mm=${mm#0}
      [ -z "$mm" ] && mm=0
      now_min=$((hh * 60 + mm))
    fi
    if [ -n "${NSS_TEST_WEEKDAY:-}" ]; then
      weekday=$NSS_TEST_WEEKDAY
    elif [ "$w" = 0 ]; then
      weekday=7
    else
      weekday=$((w + 0))
    fi
  fi
  case "$now_min" in ''|*[!0-9]*) now_min=0 ;; esac
  case "$weekday" in 1|2|3|4|5|6|7) ;; *) weekday=1 ;; esac
}

nss_rule_active_min() {
  enabled=$1
  days=$2
  s=$3
  e=$4
  [ "$enabled" = 1 ] || return 1
  in_today=0
  in_prev=0
  case ",$days," in
    *",$weekday,"*) in_today=1 ;;
  esac
  prev=$((weekday - 1))
  [ "$prev" -lt 1 ] && prev=7
  case ",$days," in
    *",$prev,"*) in_prev=1 ;;
  esac
  if [ "$s" -eq "$e" ]; then
    [ "$in_today" = 1 ] && return 0
  elif [ "$s" -lt "$e" ]; then
    [ "$in_today" = 1 ] && [ "$now_min" -ge "$s" ] && [ "$now_min" -lt "$e" ] && return 0
  else
    [ "$in_today" = 1 ] && [ "$now_min" -ge "$s" ] && return 0
    [ "$in_prev" = 1 ] && [ "$now_min" -lt "$e" ] && return 0
  fi
  return 1
}

nss_merge_actions() {
  case "$1" in
    1) [ "$desired_dnd" = 0 ] && desired_dnd=1 ;;
    2) desired_dnd=2 ;;
    3) [ "$desired_dnd" != 2 ] && desired_dnd=3 ;;
  esac
  case "$2" in
    1) desired_ringer=1 ;;
    2) [ "$desired_ringer" != 1 ] && desired_ringer=2 ;;
    3) [ "$desired_ringer" = 0 ] && desired_ringer=3 ;;
  esac
}

# Reads config and evaluates all rules for the current local time.
nss_scan() {
  nss_load_time
  lang=ru
  restore=1
  rules_total=0
  rules_enabled=0
  active_count=0
  desired_dnd=0
  desired_ringer=0
  [ -f "$NSS_CONFIG" ] || return 0
  while IFS= read -r line || [ -n "$line" ]; do
    case "$line" in
      *"$NSS_CR") line=${line%"$NSS_CR"} ;;
    esac
    case "$line" in
      ''|\#*) continue ;;
      lang=*) lang=${line#lang=} ;;
      restore=*) restore=${line#restore=} ;;
      rule=*)
        rules_total=$((rules_total + 1))
        rest=${line#rule=}
        old_ifs=$IFS
        IFS='|'
        # shellcheck disable=SC2086
        set -- $rest
        IFS=$old_ifs
        [ $# -eq 5 ] || [ $# -eq 6 ] || continue
        enabled=$1
        days=$2
        start=$3
        end=$4
        if [ $# -eq 5 ]; then
          # Legacy UI format: enabled|days|start|end|mode.
          case "$5" in
            0) dnd=0; ringer=0 ;;
            1) dnd=0; ringer=3 ;;
            2) dnd=0; ringer=2 ;;
            3) dnd=0; ringer=1 ;;
            4) dnd=1; ringer=0 ;;
            5) dnd=3; ringer=0 ;;
            6) dnd=2; ringer=0 ;;
            *) continue ;;
          esac
        elif [ $# -eq 6 ]; then
          dnd=$5
          ringer=$6
        else
          continue
        fi
        case "$days" in
          *' '*) days=$(printf '%s' "$days" | tr -d ' ') ;;
        esac
        case "$enabled" in 0|1) ;; *) continue ;; esac
        case "$dnd" in 0|1|2|3) ;; *) continue ;; esac
        case "$ringer" in 0|1|2|3) ;; *) continue ;; esac
        case "$days" in ''|*[!0-9,]*) continue ;; esac
        nss_parse_time "$start" || continue
        s_min=$parsed_min
        nss_parse_time "$end" || continue
        e_min=$parsed_min
        [ "$enabled" = 1 ] && rules_enabled=$((rules_enabled + 1))
        if nss_rule_active_min "$enabled" "$days" "$s_min" "$e_min"; then
          active_count=$((active_count + 1))
          nss_merge_actions "$dnd" "$ringer"
        fi
        ;;
    esac
  done <"$NSS_CONFIG"
  case "$restore" in 0|1) ;; *) restore=1 ;; esac
  case "$lang" in ru|en) ;; *) lang=ru ;; esac
}

nss_get_dnd() {
  if [ -n "${NSS_TEST_DND:-}" ]; then
    printf '%s\n' "$NSS_TEST_DND"
    return 0
  fi
  v=$(settings get global zen_mode 2>/dev/null)
  case "$v" in
    0|1|2|3) printf '%s\n' "$v" ;;
    *) printf '\n' ;;
  esac
}

nss_ringer_cache_read() {
  [ -f "$NSS_RINGER_CACHE" ] || return 1
  read -r _ts _v <"$NSS_RINGER_CACHE" 2>/dev/null || return 1
  case "$_ts" in ''|*[!0-9]*) return 1 ;; esac
  case "$_v" in 0|1|2) ;; *) return 1 ;; esac
  _now=$(date +%s 2>/dev/null)
  case "$_now" in ''|*[!0-9]*) _now=$_ts ;; esac
  [ $((_now - _ts)) -le 300 ] || return 1
  printf '%s\n' "$_v"
}

nss_ringer_cache_write() {
  nss_init_dirs
  case "$1" in
    0|1|2) printf '%s %s\n' "$(date +%s 2>/dev/null)" "$1" >"$NSS_RINGER_CACHE" 2>/dev/null ;;
  esac
}

nss_get_ringer_fast() {
  v=$(settings get global mode_ringer 2>/dev/null)
  case "$v" in 0|1|2) printf '%s\n' "$v"; return 0 ;; esac
  v=$(settings get system mode_ringer 2>/dev/null)
  case "$v" in 0|1|2) printf '%s\n' "$v"; return 0 ;; esac
  printf '\n'
}

nss_get_ringer_dumpsys() {
  d=$(dumpsys audio 2>/dev/null | grep -i -m1 'ringer mode')
  case "$d" in
    *SILENT*) printf '0\n' ;;
    *VIBRATE*) printf '1\n' ;;
    *NORMAL*) printf '2\n' ;;
    *': 0'*|*'=0'*|*'= 0'*) printf '0\n' ;;
    *': 1'*|*'=1'*|*'= 1'*) printf '1\n' ;;
    *': 2'*|*'=2'*|*'= 2'*) printf '2\n' ;;
    *) printf '\n' ;;
  esac
}

nss_get_ringer() {
  if [ -n "${NSS_TEST_RINGER:-}" ]; then
    printf '%s\n' "$NSS_TEST_RINGER"
    return 0
  fi
  # Settings.Global.MODE_RINGER can be stale (0) even when the phone is
  # actually ringing normally. Prefer AudioService's dumpsys value.
  v=$(nss_get_ringer_dumpsys)
  if [ -n "$v" ]; then
    nss_ringer_cache_write "$v"
    printf '%s\n' "$v"
    return 0
  fi
  v=$(nss_get_ringer_fast)
  if [ -n "$v" ]; then
    nss_ringer_cache_write "$v"
    printf '%s\n' "$v"
    return 0
  fi
  v=$(nss_ringer_cache_read) && { printf '%s\n' "$v"; return 0; }
  printf '\n'
}

# IAudioService/INotificationManager transaction codes are stable within an
# API level. These are used when the 'cmd' shell command is unavailable.
nss_notification_tx_code() {
  case "$1" in
    26|27) printf '49\n' ;;
    28) printf '58\n' ;;
    29) printf '70\n' ;;
    30) printf '84\n' ;;
    31|32) printf '86\n' ;;
    33|34) printf '88\n' ;;
    35) printf '90\n' ;;
    36) printf '94\n' ;;
    *) printf '\n' ;;
  esac
}

nss_dnd_to_filter() {
  case "$1" in
    0) printf '1\n' ;;
    1) printf '2\n' ;;
    2) printf '3\n' ;;
    3) printf '4\n' ;;
    *) return 1 ;;
  esac
}

nss_apply_dnd_service() {
  filter=$(nss_dnd_to_filter "$1") || return 1
  code=$(nss_notification_tx_code "$(nss_api)")
  [ -n "$code" ] || return 1
  command -v service >/dev/null 2>&1 || return 1
  out=$(service call notification "$code" s16 "android" i32 "$filter" 2>&1)
  case "$out" in
    *Error*|*error*|*Exception*|*exception*|*'does not exist'*) return 1 ;;
  esac
  i=0
  while [ "$i" -lt 5 ]; do
    cur=$(nss_get_dnd)
    [ "$cur" = "$1" ] && return 0
    sleep 0.2 2>/dev/null || sleep 1
    i=$((i + 1))
  done
  return 1
}

nss_apply_dnd() {
  dnd=$1
  case "$dnd" in
    0|1|2|3) ;;
    *) return 1 ;;
  esac
  if [ "${NSS_DRY_RUN:-0}" = 1 ]; then
    printf 'dnd=%s\n' "$dnd" >>"${NSS_CMD_LOG:-/dev/null}"
    NSS_TEST_DND=$dnd
    return 0
  fi
  case "$dnd" in
    0) mode=off ;;
    1) mode=priority ;;
    2) mode=none ;;
    3) mode=alarms ;;
  esac
  if [ "$(nss_api)" -ge 30 ] && command -v cmd >/dev/null 2>&1; then
    if cmd notification set_dnd "$mode" >/dev/null 2>&1; then
      i=0
      while [ "$i" -lt 5 ]; do
        cur=$(nss_get_dnd)
        if [ "$cur" = "$dnd" ]; then
          nss_log "DND -> $mode (cmd notification)"
          return 0
        fi
        sleep 0.2 2>/dev/null || sleep 1
        i=$((i + 1))
      done
      nss_log "WARN: cmd notification returned success but DND is $cur; trying settings"
    fi
  fi
  if nss_apply_dnd_service "$dnd"; then
    nss_log "DND -> $dnd (service call)"
    return 0
  fi
  if settings put global zen_mode "$dnd" >/dev/null 2>&1; then
    nss_log "DND -> $dnd (settings)"
    return 0
  fi
  nss_log "ERROR: could not set DND to $dnd"
  return 1
}

# Older Android versions have no 'cmd audio' command. IAudioService transaction
# codes for setRingerModeInternal(int, String) are stable within each API level.
nss_ringer_tx_code() {
  case "$1" in
    24|25|26|27) printf '14\n' ;;
    28) printf '18\n' ;;
    29) printf '27\n' ;;
    30) printf '32\n' ;;
    31|32) printf '33\n' ;;
    33) printf '35\n' ;;
    34|35) printf '42\n' ;;
    36) printf '49\n' ;;
    *) printf '\n' ;;
  esac
}

# Raw ringer values match Settings.Global.MODE_RINGER:
# 0 = silent, 1 = vibrate, 2 = normal.
nss_apply_ringer_raw() {
  raw=$1
  case "$raw" in
    0) mode=SILENT ;;
    1) mode=VIBRATE ;;
    2) mode=NORMAL ;;
    *) return 1 ;;
  esac
  if [ "${NSS_DRY_RUN:-0}" = 1 ]; then
    printf 'ringer=%s\n' "$raw" >>"${NSS_CMD_LOG:-/dev/null}"
    NSS_TEST_RINGER=$raw
    return 0
  fi
  if command -v cmd >/dev/null 2>&1; then
    if cmd audio set-ringer-mode "$mode" >/dev/null 2>&1; then
      cur=$(nss_get_ringer)
      if [ -z "$cur" ] || [ "$cur" = "$raw" ]; then
        nss_ringer_cache_write "$raw"
        nss_log "ringer -> $mode (cmd audio)"
        return 0
      fi
      i=0
      while [ "$i" -lt 5 ]; do
        sleep 0.2 2>/dev/null || sleep 1
        cur=$(nss_get_ringer)
        if [ -z "$cur" ] || [ "$cur" = "$raw" ]; then
          nss_log "ringer -> $mode (cmd audio)"
          return 0
        fi
        i=$((i + 1))
      done
      nss_log "WARN: cmd audio returned success but ringer is $cur; trying service call"
    fi
  fi
  code=$(nss_ringer_tx_code "$(nss_api)")
  if [ -n "$code" ] && command -v service >/dev/null 2>&1; then
    out=$(service call audio "$code" i32 "$raw" s16 "notifications_scheduler" 2>&1)
    case "$out" in
      *Error*|*error*|*Exception*|*exception*|*'does not exist'*) ;;
      *)
        cur=$(nss_get_ringer)
        if [ "$cur" = "$raw" ]; then
          nss_log "ringer -> $mode (service call)"
        else
          nss_log "ringer -> $mode (service call, unverified)"
        fi
        nss_ringer_cache_write "$raw"
        return 0
        ;;
    esac
  fi
  if settings put global mode_ringer "$raw" >/dev/null 2>&1; then
    nss_ringer_cache_write "$raw"
    nss_log "WARN: ringer fallback used settings only ($mode)"
    return 0
  fi
  nss_log "ERROR: could not set ringer to $mode"
  return 1
}

nss_baseline_exists() {
  [ -f "$NSS_BASELINE" ]
}

nss_write_baseline() {
  _bd=$1
  _br=$2
  nss_init_dirs
  {
    printf 'saved_dnd=%s\n' "$_bd"
    printf 'saved_ringer=%s\n' "$_br"
  } >"$NSS_BASELINE.tmp"
  chmod 600 "$NSS_BASELINE.tmp" 2>/dev/null
  mv "$NSS_BASELINE.tmp" "$NSS_BASELINE" 2>/dev/null
}

nss_load_baseline() {
  base_dnd=""
  base_ringer=""
  [ -f "$NSS_BASELINE" ] || return 1
  _seen=0
  while IFS='=' read -r k v; do
    case "$k" in
      saved_dnd) base_dnd=$v; _seen=1 ;;
      saved_ringer) base_ringer=$v; _seen=1 ;;
    esac
  done <"$NSS_BASELINE"
  case "$base_dnd" in 0|1|2|3|'') ;; *) base_dnd="" ;; esac
  case "$base_ringer" in 0|1|2|'') ;; *) base_ringer="" ;; esac
  [ "$_seen" = 1 ]
}

# Used when the active state file was lost but the baseline survived.
nss_recover_baseline() {
  nss_load_baseline || { rm -f "$NSS_BASELINE" 2>/dev/null; return 0; }
  failed=0
  if [ "$restore" = 1 ]; then
    nss_apply_ringer_raw "${base_ringer:-2}" || failed=1
    nss_apply_dnd "${base_dnd:-0}" || failed=1
  else
    nss_apply_dnd 0 || failed=1
    nss_apply_ringer_raw 2 || failed=1
  fi
  if [ "$failed" = 1 ]; then
    nss_log 'baseline recovery failed; will retry'
    return 1
  fi
  rm -f "$NSS_BASELINE"
  nss_log "recovered baseline after state loss (dnd=${base_dnd:-?} ringer=${base_ringer:-?})"
  return 0
}

nss_save_state() {
  nss_init_dirs
  # Keep the pre-schedule baseline separate from the working state: if the
  # state file is lost mid-schedule, we must not capture the already-applied
  # rule values as the "original".
  if nss_load_baseline; then
    cur_dnd=$base_dnd
    cur_ringer=$base_ringer
  else
    cur_dnd=$(nss_get_dnd)
    cur_ringer=$(nss_get_ringer)
    nss_write_baseline "$cur_dnd" "$cur_ringer"
  fi
  {
    printf 'active=1\n'
    printf 'saved_dnd=%s\n' "$cur_dnd"
    printf 'saved_ringer=%s\n' "$cur_ringer"
    printf 'dnd_touched=0\n'
    printf 'ringer_touched=0\n'
    printf 'ringer_ignored=0\n'
    printf 'dnd_ringer_fixed=0\n'
  } >"$NSS_STATE.tmp"
  chmod 600 "$NSS_STATE.tmp" 2>/dev/null
  mv "$NSS_STATE.tmp" "$NSS_STATE" 2>/dev/null
  nss_log "schedule active; baseline dnd=${cur_dnd:-?} ringer=${cur_ringer:-?}"
}

nss_load_state() {
  state_active=0
  saved_dnd=""
  saved_ringer=""
  dnd_touched=0
  ringer_touched=0
  ringer_ignored=0
  dnd_ringer_fixed=0
  [ -f "$NSS_STATE" ] || return 0
  while IFS='=' read -r k v; do
    case "$k" in
      active) state_active=$v ;;
      saved_dnd) saved_dnd=$v ;;
      saved_ringer) saved_ringer=$v ;;
      dnd_touched) dnd_touched=$v ;;
      ringer_touched) ringer_touched=$v ;;
      ringer_ignored) ringer_ignored=$v ;;
      dnd_ringer_fixed) dnd_ringer_fixed=$v ;;
    esac
  done <"$NSS_STATE"
  case "$state_active" in 0|1) ;; *) state_active=0 ;; esac
  case "$saved_dnd" in 0|1|2|3|'') ;; *) saved_dnd="" ;; esac
  case "$saved_ringer" in 0|1|2|'') ;; *) saved_ringer="" ;; esac
  case "$dnd_touched" in 0|1) ;; *) dnd_touched=0 ;; esac
  case "$ringer_touched" in 0|1) ;; *) ringer_touched=0 ;; esac
  case "$ringer_ignored" in 0|1) ;; *) ringer_ignored=0 ;; esac
  case "$dnd_ringer_fixed" in 0|1) ;; *) dnd_ringer_fixed=0 ;; esac
}

nss_mark_touched() {
  _k=$1
  [ -f "$NSS_STATE" ] || return 0
  grep -q "^$_k=1$" "$NSS_STATE" 2>/dev/null && return 0
  if grep -q "^$_k=" "$NSS_STATE" 2>/dev/null; then
    sed -i "s/^$_k=.*/$_k=1/" "$NSS_STATE"
  else
    printf '%s=1\n' "$_k" >>"$NSS_STATE"
  fi
  return 0
}

nss_sync_dnd() {
  desired=$1
  if [ "$desired" != 0 ]; then
    target=$desired
  elif [ "$dnd_touched" = 1 ]; then
    if [ "$restore" = 1 ]; then
      target=$saved_dnd
      [ -n "$target" ] || return 0
    else
      target=0
    fi
  else
    # This rule set does not manage DND; leave it alone.
    return 0
  fi
  [ -n "$target" ] || return 0
  cur=$(nss_get_dnd)
  if [ "$cur" != "$target" ]; then
    if [ "$desired" != 0 ] && [ "$dnd_touched" = 1 ]; then
      nss_log "DND changed externally (cur=${cur:-?} target=$target); re-applying"
    fi
    if nss_apply_dnd "$target"; then
      if [ "$desired" != 0 ]; then
        dnd_touched=1
        nss_mark_touched dnd_touched
      fi
    fi
  elif [ "$desired" != 0 ] && [ -n "$saved_dnd" ] && [ "$saved_dnd" != "$target" ]; then
    # The baseline differs from the rule target: the module owns this change
    # even if an earlier apply already put the system at the target.
    dnd_touched=1
    nss_mark_touched dnd_touched
  fi
}

nss_sync_dnd_off() {
  cur=$(nss_get_dnd)
  if [ "$cur" != 0 ]; then
    if nss_apply_dnd 0; then
      dnd_touched=1
      nss_mark_touched dnd_touched
    fi
  elif [ -n "$saved_dnd" ] && [ "$saved_dnd" != 0 ]; then
    dnd_touched=1
    nss_mark_touched dnd_touched
  fi
}

nss_sync_ringer() {
  desired=$1
  if [ "$desired" != 0 ]; then
    case "$desired" in
      1) target=0 ;;
      2) target=1 ;;
      3) target=2 ;;
      *) return 0 ;;
    esac
  elif [ "$ringer_touched" = 1 ]; then
    if [ "$restore" = 1 ]; then
      target=$saved_ringer
      [ -n "$target" ] || return 0
    else
      target=2
    fi
  else
    # This rule set does not manage the ringer; leave it alone.
    return 0
  fi
  [ -n "$target" ] || return 0
  cur=$(nss_get_ringer)
  if [ "$cur" != "$target" ]; then
    if [ "$desired" != 0 ] && [ "$ringer_touched" = 1 ]; then
      nss_log "ringer changed externally (cur=${cur:-?} target=$target); re-applying"
    fi
    if nss_apply_ringer_raw "$target"; then
      if [ "$desired" != 0 ]; then
        ringer_touched=1
        nss_mark_touched ringer_touched
      fi
    fi
  elif [ "$desired" != 0 ] && [ -n "$saved_ringer" ] && [ "$saved_ringer" != "$target" ]; then
    ringer_touched=1
    nss_mark_touched ringer_touched
  fi
}

nss_restore_state() {
  [ "$state_active" = 1 ] || return 0
  failed=0
  # Restore the ringer before DND: DND is the authoritative final state and
  # may itself set the ringer mode. If the baseline value is unknown, fall
  # back to normal ringer / DND off instead of leaving the phone silent.
  if [ "$restore" = 1 ]; then
    _rtarget=${saved_ringer:-2}
    _dtarget=${saved_dnd:-0}
  else
    _rtarget=2
    _dtarget=0
  fi
  if [ "$ringer_touched" = 1 ]; then
    nss_apply_ringer_raw "$_rtarget" || failed=1
  fi
  if [ "$dnd_touched" = 1 ]; then
    nss_apply_dnd "$_dtarget" || failed=1
  fi
  if [ "$failed" = 1 ]; then
    nss_log 'restore failed; will retry'
    return 1
  fi
  rm -f "$NSS_STATE" "$NSS_BASELINE"
  state_active=0
  nss_log "restored (restore=$restore touched dnd=$dnd_touched ringer=$ringer_touched saved_dnd=${saved_dnd:-?} saved_ringer=${saved_ringer:-?})"
  return 0
}

nss_pid_is_scheduler() {
  [ -n "$1" ] || return 1
  [ -r "/proc/$1/cmdline" ] || return 1
  grep -aq 'scheduler.sh' "/proc/$1/cmdline" 2>/dev/null
}

nss_pid_is_supervisor() {
  [ -n "$1" ] || return 1
  [ -r "/proc/$1/cmdline" ] || return 1
  grep -aq 'notif-supervisor.sh' "/proc/$1/cmdline" 2>/dev/null
}

nss_acquire_lock() {
  i=0
  while ! mkdir "$NSS_LOCK" 2>/dev/null; do
    [ -d "$NSS_LOCK" ] || return 1
    i=$((i + 1))
    if [ "$i" -ge 30 ]; then
      pid=$(cat "$NSS_LOCK/pid" 2>/dev/null)
      if [ -z "$pid" ] || ! kill -0 "$pid" 2>/dev/null; then
        rm -rf "$NSS_LOCK" 2>/dev/null
        i=0
        continue
      fi
      return 1
    fi
    sleep 0.2 2>/dev/null || sleep 1
  done
  printf '%s\n' "$$" >"$NSS_LOCK/pid" 2>/dev/null
  return 0
}

nss_release_lock() {
  pid=$(cat "$NSS_LOCK/pid" 2>/dev/null)
  if [ -z "$pid" ] || [ "$pid" = "$$" ]; then
    rm -rf "$NSS_LOCK" 2>/dev/null
  fi
  return 0
}

nss_is_enabled() {
  _v=1
  if [ -f "$NSS_CONFIG" ]; then
    while IFS= read -r _line || [ -n "$_line" ]; do
      case "$_line" in
        enabled=*) _v=${_line#enabled=} ;;
      esac
    done <"$NSS_CONFIG"
  fi
  case "$_v" in 0|1) printf '%s\n' "$_v" ;; *) printf '1\n' ;; esac
}

nss_config_set() {
  _key=$1
  _val=$2
  nss_init_dirs
  if [ ! -f "$NSS_CONFIG" ]; then
    printf '# modules_magisk notifications v1\n' >"$NSS_CONFIG"
  fi
  if grep -q "^$_key=" "$NSS_CONFIG" 2>/dev/null; then
    sed -i "s/^$_key=.*/$_key=$_val/" "$NSS_CONFIG"
  else
    printf '%s=%s\n' "$_key" "$_val" >>"$NSS_CONFIG"
  fi
  chmod 600 "$NSS_CONFIG" 2>/dev/null
}

nss_stop_daemon() {
  if [ -f "$NSS_DATA_DIR/supervisor.pid" ]; then
    _spid=$(cat "$NSS_DATA_DIR/supervisor.pid" 2>/dev/null)
    case "$_spid" in
      ''|*[!0-9]*) ;;
      *) nss_pid_is_supervisor "$_spid" && kill "$_spid" 2>/dev/null ;;
    esac
    rm -f "$NSS_DATA_DIR/supervisor.pid"
  fi
  if [ -f "$NSS_DATA_DIR/daemon.pid" ]; then
    _pid=$(cat "$NSS_DATA_DIR/daemon.pid" 2>/dev/null)
    case "$_pid" in
      ''|*[!0-9]*) ;;
      *) nss_pid_is_scheduler "$_pid" && kill "$_pid" 2>/dev/null ;;
    esac
    rm -f "$NSS_DATA_DIR/daemon.pid"
  fi
}

nss_start_daemon() {
  nss_init_dirs
  nss_stop_daemon
  _moddir=${NSS_MODDIR:-}
  [ -n "$_moddir" ] || return 1
  _target=$_moddir/bin/notif-scheduler.sh
  [ -f "$_moddir/bin/notif-supervisor.sh" ] && _target=$_moddir/bin/notif-supervisor.sh
  [ -f "$_target" ] || return 1
  if command -v setsid >/dev/null 2>&1; then
    setsid sh "$_target" >>"$NSS_LOG" 2>&1 </dev/null &
  elif command -v nohup >/dev/null 2>&1; then
    nohup sh "$_target" >>"$NSS_LOG" 2>&1 </dev/null &
  else
    sh "$_target" >>"$NSS_LOG" 2>&1 </dev/null &
  fi
}

nss_set_enabled() {
  _val=$1
  case "$_val" in 0|1) ;; *) return 2 ;; esac
  nss_config_set enabled "$_val"
  if [ "$_val" = 1 ]; then
    nss_tick >/dev/null 2>&1 || nss_log "enable: initial tick failed; daemon will retry"
    nss_start_daemon || { nss_log "enable: failed to start daemon"; return 1; }
  else
    if ! nss_restore_all; then
      # Keep the daemon alive: nss_tick sees enabled=0 and retries the restore.
      nss_log "disable: restore failed; keeping daemon for retry"
      return 1
    fi
    nss_stop_daemon
  fi
  return 0
}

nss_tick() {
  nss_acquire_lock || return 0
  nss_scan
  if [ "$(nss_is_enabled)" != 1 ]; then
    nss_load_state
    if [ "$state_active" = 1 ]; then
      nss_restore_state
    elif nss_baseline_exists; then
      nss_recover_baseline
    fi
    nss_release_lock
    return 0
  fi
  nss_load_state
  if [ "$active_count" -gt 0 ] && { [ "$desired_dnd" != 0 ] || [ "$desired_ringer" != 0 ]; }; then
    if [ "$state_active" != 1 ]; then
      nss_save_state
      nss_load_state
    fi
    if [ "$desired_dnd" != 0 ]; then
      # Restore a ringer left by a previous ringer rule only once, on the
      # first DND tick. Doing it every minute makes ringer NORMAL turn DND
      # off, then we re-apply DND, and the phone oscillates.
      if [ "$dnd_ringer_fixed" != 1 ]; then
        if [ "$ringer_touched" = 1 ]; then
          nss_sync_ringer 0
        fi
        dnd_ringer_fixed=1
        nss_mark_touched dnd_ringer_fixed
      fi
      # DND modes: DND owns the ringer; never set a ringer mode alongside it.
      if [ "$desired_ringer" != 0 ] && [ "$ringer_ignored" = 0 ]; then
        nss_log "DND=$desired_dnd controls the ringer; ringer action ignored"
        ringer_ignored=1
        nss_mark_touched ringer_ignored
      fi
      nss_sync_dnd "$desired_dnd"
      # DND may change the ringer as a side effect (and some ROMs do it
      # asynchronously). Track the ringer so it is restored when DND ends,
      # but do not touch it while DND is active.
      ringer_touched=1
      nss_mark_touched ringer_touched
    elif [ "$desired_ringer" != 0 ]; then
      # Ringer modes (sound/vibrate/silent): DND must be off.
      nss_sync_dnd_off
      nss_sync_ringer "$desired_ringer"
    else
      nss_sync_dnd 0
      nss_sync_ringer 0
    fi
  elif [ "$state_active" = 1 ]; then
    nss_restore_state
  elif nss_baseline_exists; then
    nss_recover_baseline
  fi
  nss_release_lock
}

nss_restore_all() {
  nss_acquire_lock || return 1
  nss_scan
  nss_load_state
  if [ "$state_active" = 1 ]; then
    nss_restore_state
  else
    nss_recover_baseline
  fi
  rc=$?
  nss_release_lock
  return "$rc"
}

nss_status() {
  _enabled=$(nss_is_enabled)
  nss_scan
  nss_load_state
  active=0
  if [ "$_enabled" = 1 ] && [ "$active_count" -gt 0 ] && { [ "$desired_dnd" != 0 ] || [ "$desired_ringer" != 0 ]; }; then
    active=1
  fi
  printf 'enabled=%s\n' "$_enabled"
  printf 'version=%s\n' "$(nss_version)"
  printf 'api=%s\n' "$(nss_api)"
  printf 'lang=%s\n' "$lang"
  printf 'restore=%s\n' "$restore"
  printf 'now=%s\n' "$now_iso"
  printf 'weekday=%s\n' "$weekday"
  printf 'now_min=%s\n' "$now_min"
  printf 'active=%s\n' "$active"
  printf 'active_rules=%s\n' "$active_count"
  printf 'rules_total=%s\n' "$rules_total"
  printf 'rules_enabled=%s\n' "$rules_enabled"
  printf 'dnd=%s\n' "$(nss_get_dnd)"
  printf 'ringer=%s\n' "$(nss_get_ringer)"
  printf 'state_active=%s\n' "$state_active"
  printf 'saved_dnd=%s\n' "$saved_dnd"
  printf 'saved_ringer=%s\n' "$saved_ringer"
  printf 'desired_dnd=%s\n' "$desired_dnd"
  printf 'desired_ringer=%s\n' "$desired_ringer"
  printf 'dnd_touched=%s\n' "$dnd_touched"
  printf 'ringer_touched=%s\n' "$ringer_touched"
  _old=0
  _old_dir=${NSS_OLD_MODULE_DIR:-/data/adb/modules/notifications_scheduler}
  if [ -d "$_old_dir" ] && [ ! -f "$_old_dir/remove" ] && [ ! -f "$_old_dir/disable" ]; then
    _old=1
  fi
  printf 'old_module=%s\n' "$_old"
  _sup=dead
  _spid=$(cat "$NSS_DATA_DIR/supervisor.pid" 2>/dev/null)
  nss_pid_is_supervisor "$_spid" && _sup=alive
  printf 'supervisor=%s\n' "$_sup"
  _base=0
  nss_baseline_exists && _base=1
  printf 'baseline=%s\n' "$_base"
}

nss_log_tail() {
  _n=${1:-200}
  case "$_n" in ''|*[!0-9]*) _n=200 ;; esac
  [ -f "$NSS_LOG" ] && tail -n "$_n" "$NSS_LOG"
  return 0
}
