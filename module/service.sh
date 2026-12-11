#!/system/bin/sh
# late_start service: запускает планировщик уведомлений и миграцию Private DNS.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk
mkdir -p "$DATA_DIR/notifications" "$DATA_DIR/dns" 2>/dev/null

# --- Bluetooth: применить настройку сразу, не дожидаясь DNS-ожидания ---
if [ -f "$MODDIR/bin/btctl" ]; then
  sh "$MODDIR/bin/btctl" apply --no-restart >/dev/null 2>&1
fi

# --- Migration: stop the removed Private DNS daemon and restore its setting ---
if [ -f "$MODDIR/bin/dns-cleanup.sh" ]; then
  sh "$MODDIR/bin/dns-cleanup.sh" >/dev/null 2>&1
fi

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

