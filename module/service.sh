#!/system/bin/sh
# late_start service: запускает планировщик уведомлений и миграцию Private DNS.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=${MODULES_MAGISK_DATA_DIR:-/data/adb/modules_magisk}
mkdir -p "$DATA_DIR/notifications" "$DATA_DIR/dns" 2>/dev/null

# --- Bluetooth: применить настройку сразу, не дожидаясь DNS-ожидания ---
if [ -f "$MODDIR/bin/btctl" ]; then
  sh "$MODDIR/bin/btctl" apply --no-restart >/dev/null 2>&1
fi

# --- Zram: остановить вендорский swap (если включено) и применить конфиг ---
if [ -f "$MODDIR/bin/zramctl" ]; then
  sh "$MODDIR/bin/zramctl" vendor-apply >/dev/null 2>&1
  sh "$MODDIR/bin/zramctl" apply --boot >/dev/null 2>&1
  sh "$MODDIR/bin/zramctl" lmkd-apply --late >/dev/null 2>&1
fi

# --- Migration: stop the removed Private DNS daemon and restore its setting ---
if [ -f "$MODDIR/bin/dns-cleanup.sh" ]; then
  sh "$MODDIR/bin/dns-cleanup.sh" >/dev/null 2>&1
fi

# --- App icons for the task manager / debloater (background, once per boot) ---
if [ -f "$MODDIR/bin/appicons.dex" ] && [ -f "$MODDIR/bin/icon-boot.sh" ]; then
  if command -v setsid >/dev/null 2>&1; then
    setsid sh "$MODDIR/bin/icon-boot.sh" >/dev/null 2>&1 &
  elif command -v nohup >/dev/null 2>&1; then
    nohup sh "$MODDIR/bin/icon-boot.sh" >/dev/null 2>&1 &
  else
    sh "$MODDIR/bin/icon-boot.sh" >/dev/null 2>&1 &
  fi
fi

# --- Уведомления: планировщик тихого режима ---
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
  (
    NSS_MODDIR="$MODDIR"
    export NSS_MODDIR
    # shellcheck disable=SC1091
    . "$MODDIR/bin/notif-lib.sh"
    nss_init_dirs
    # No rules: nothing to schedule, so do not keep a daemon running.
    if [ "$(nss_is_enabled)" = 1 ] && nss_has_rules; then
      nss_start_daemon
    fi
  )
fi

