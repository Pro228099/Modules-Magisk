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
    NSS_MODDIR="$MODDIR"
    export NSS_MODDIR
    if [ "$(nss_is_enabled)" = 1 ]; then
      nss_start_daemon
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
    if [ "$ENABLED" != true ]; then
      log_msg "service.sh: ENABLED=false, private DNS watcher not started"
    elif [ "$AUTO_START" = true ]; then
      start_daemon
      log_msg "service.sh: private DNS daemon launched"
    else
      log_msg "service.sh: AUTO_START=false, private DNS watcher not started"
    fi
  )
fi

# --- Bluetooth: применить настройку (best effort, без перезапуска BT) ---
if [ -f "$MODDIR/bin/btctl" ]; then
  sh "$MODDIR/bin/btctl" apply --no-restart >/dev/null 2>&1
fi
