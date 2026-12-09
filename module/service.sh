#!/system/bin/sh
# late_start service: запускает планировщик уведомлений и демон Private DNS.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk
mkdir -p "$DATA_DIR/notifications" "$DATA_DIR/dns" 2>/dev/null

# --- Уведомления: планировщик тихого режима ---
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
  (
    # shellcheck disable=SC1091
    . "$MODDIR/bin/notif-lib.sh"
    nss_init_dirs
    if [ -f "$NSS_DATA_DIR/daemon.pid" ]; then
      pid=$(cat "$NSS_DATA_DIR/daemon.pid" 2>/dev/null)
      case "$pid" in
        ''|*[!0-9]*) ;;
        *) if nss_pid_is_scheduler "$pid"; then kill "$pid" 2>/dev/null; sleep 1; fi ;;
      esac
      rm -f "$NSS_DATA_DIR/daemon.pid"
    fi
    if command -v setsid >/dev/null 2>&1; then
      setsid sh "$MODDIR/bin/notif-scheduler.sh" >>"$NSS_LOG" 2>&1 </dev/null &
    elif command -v nohup >/dev/null 2>&1; then
      nohup sh "$MODDIR/bin/notif-scheduler.sh" >>"$NSS_LOG" 2>&1 </dev/null &
    else
      sh "$MODDIR/bin/notif-scheduler.sh" >>"$NSS_LOG" 2>&1 </dev/null &
    fi
  )
fi

# --- Private DNS: ждём завершения загрузки и поднимаем демон ---
if [ -f "$MODDIR/bin/dns-common.sh" ]; then
  (
    # shellcheck disable=SC1091
    . "$MODDIR/bin/dns-common.sh"
    dns_init_dirs
    load_config
    if [ ! -f "$CONF_FILE" ]; then
      cp "$MODDIR/dns.conf" "$CONF_FILE" 2>/dev/null
      chmod 600 "$CONF_FILE" 2>/dev/null
    fi
    load_config
    i=0
    while [ "$($GETPROP_BIN sys.boot_completed 2>/dev/null)" != "1" ]; do
      sleep 2
      i=$((i + 1))
      [ "$i" -ge 150 ] && break
    done
    sleep "$CHECK_INTERVAL"
    if [ "$AUTO_START" = true ]; then
      start_daemon
      log_msg "service.sh: private DNS daemon launched"
    else
      log_msg "service.sh: AUTO_START=false, private DNS watcher not started"
    fi
  )
fi
