# Shared shell compatibility layer for the Notifications Scheduler.
# Complex engine functions forward to `mmctl notif _<func>`; pure helpers
# (time parsing, DND/ringer reads, tx codes, locks) stay in shell because
# the tests and callers rely on shell variables and shell-function overrides.

NSS_DATA_DIR=${NSS_DATA_DIR:-/data/adb/modules_magisk/notifications}
NSS_CONFIG=${NSS_CONFIG:-$NSS_DATA_DIR/config}
NSS_STATE=${NSS_STATE:-$NSS_DATA_DIR/state}
NSS_BASELINE=${NSS_BASELINE:-$NSS_DATA_DIR/baseline}
NSS_RINGER_CACHE=${NSS_RINGER_CACHE:-$NSS_DATA_DIR/ringer.cache}
NSS_LOG=${NSS_LOG:-$NSS_DATA_DIR/scheduler.log}
NSS_LOCK=${NSS_LOCK:-$NSS_DATA_DIR/lock}
set -f

nss_mmctl() {
  if [ -n "${NSS_MMCTL_BIN:-}" ] && [ -x "$NSS_MMCTL_BIN" ]; then
    _nss_bin=$NSS_MMCTL_BIN
  elif [ -n "${MMCTL_BIN:-}" ] && [ -x "$MMCTL_BIN" ]; then
    _nss_bin=$MMCTL_BIN
  elif [ -n "${NSS_MODDIR:-}" ] && [ -x "$NSS_MODDIR/bin/mmctl" ]; then
    _nss_bin=$NSS_MODDIR/bin/mmctl
  elif [ -x "$PWD/module/bin/mmctl" ]; then
    _nss_bin=$PWD/module/bin/mmctl
  elif [ -x "$PWD/bin/mmctl" ]; then
    _nss_bin=$PWD/bin/mmctl
  elif command -v mmctl >/dev/null 2>&1; then
    _nss_bin=mmctl
  else
    return 127
  fi
  NSS_TEST_DND=${NSS_TEST_DND-} NSS_TEST_RINGER=${NSS_TEST_RINGER-} \
  NSS_TEST_NOW_MIN=${NSS_TEST_NOW_MIN-} NSS_TEST_WEEKDAY=${NSS_TEST_WEEKDAY-} \
  "$_nss_bin" "$@"
}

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
  # Settings.Global.MODE_RINGER can be stale; AudioService's dumpsys wins.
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

nss_baseline_exists() {
  [ -f "$NSS_BASELINE" ]
}

nss_write_baseline() {
  nss_init_dirs
  {
    printf 'saved_dnd=%s\n' "$1"
    printf 'saved_ringer=%s\n' "$2"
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

nss_has_rules() {
  [ -f "$NSS_CONFIG" ] && grep -q '^rule=' "$NSS_CONFIG" 2>/dev/null
}

nss_config_set() {
  _key=$1
  _val=$2
  nss_init_dirs
  if [ ! -f "$NSS_CONFIG" ]; then
    printf '# modules_magisk notifications v1\n' >"$NSS_CONFIG"
  fi
  if grep -q "^$_key=" "$NSS_CONFIG" 2>/dev/null; then
    grep -v "^$_key=" "$NSS_CONFIG" >"$NSS_CONFIG.tmp" 2>/dev/null || :
    mv "$NSS_CONFIG.tmp" "$NSS_CONFIG" 2>/dev/null || :
  fi
  printf '%s=%s\n' "$_key" "$_val" >>"$NSS_CONFIG"
  chmod 600 "$NSS_CONFIG" 2>/dev/null
}

nss_pid_is_scheduler() {
  [ -n "$1" ] || return 1
  [ -r "/proc/$1/cmdline" ] || return 1
  # Matches both the old 'notif-scheduler.sh' and 'mmctl notif-scheduler'.
  grep -aq 'notif-scheduler' "/proc/$1/cmdline" 2>/dev/null
}

nss_pid_is_supervisor() {
  [ -n "$1" ] || return 1
  [ -r "/proc/$1/cmdline" ] || return 1
  # Matches both the old 'notif-supervisor.sh' and 'mmctl notif-supervisor'.
  grep -aq 'notif-supervisor' "/proc/$1/cmdline" 2>/dev/null
}

nss_boot_id() {
  _bid=
  _bf=${MM_BOOT_ID_FILE:-/proc/sys/kernel/random/boot_id}
  [ -f "$_bf" ] && read -r _bid <"$_bf" 2>/dev/null
  printf '%s\n' "$_bid"
}

nss_acquire_lock() {
  i=0
  _boot_broke=0
  while ! mkdir "$NSS_LOCK" 2>/dev/null; do
    [ -d "$NSS_LOCK" ] || return 1
    _cur_boot=$(nss_boot_id)
    _saved_boot=$(cat "$NSS_LOCK/boot_id" 2>/dev/null)
    if [ -n "$_cur_boot" ] && [ -n "$_saved_boot" ] && [ "$_cur_boot" != "$_saved_boot" ]; then
      # The holder predates the last reboot; its pid may be reused.
      [ "$_boot_broke" = 1 ] && return 1
      _boot_broke=1
      rm -rf "$NSS_LOCK" 2>/dev/null
      i=0
      continue
    fi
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
  _cur_boot=$(nss_boot_id)
  [ -n "$_cur_boot" ] && printf '%s\n' "$_cur_boot" >"$NSS_LOCK/boot_id" 2>/dev/null
  return 0
}

nss_release_lock() {
  pid=$(cat "$NSS_LOCK/pid" 2>/dev/null)
  if [ -z "$pid" ] || [ "$pid" = "$$" ]; then
    rm -rf "$NSS_LOCK" 2>/dev/null
  fi
  return 0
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
      nss_log "disable: restore failed; keeping daemon for retry"
      return 1
    fi
    nss_stop_daemon
  fi
  return 0
}

nss_scan() {
  _out=$(nss_mmctl notif _scan) || return 0
  eval "$_out"
}

nss_tick() {
  _out=$(nss_mmctl notif _tick) || return 0
  eval "$_out"
}

nss_restore_all() {
  _out=$(nss_mmctl notif _restore-all)
  _rc=$?
  eval "$_out"
  return "$_rc"
}

nss_apply_dnd() {
  _out=$(nss_mmctl notif _apply-dnd "$1")
  _rc=$?
  eval "$_out"
  return "$_rc"
}

nss_apply_ringer_raw() {
  _out=$(nss_mmctl notif _apply-ringer "$1")
  _rc=$?
  eval "$_out"
  return "$_rc"
}

nss_status() {
  nss_mmctl notif status
}

nss_log_tail() {
  _n=${1:-200}
  case "$_n" in ''|*[!0-9]*) _n=200 ;; esac
  [ -f "$NSS_LOG" ] && tail -n "$_n" "$NSS_LOG"
  return 0
}

