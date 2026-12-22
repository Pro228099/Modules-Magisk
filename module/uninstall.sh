#!/system/bin/sh
# Удаление модуля: останавливаем демоны и возвращаем настройки.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk

# Private DNS (removed subsystem): stop the old daemon and restore its setting.
if [ -f "$MODDIR/bin/dns-cleanup.sh" ]; then
  sh "$MODDIR/bin/dns-cleanup.sh" >/dev/null 2>&1
fi

# Уведомления: остановить планировщик и вернуть DND/звонок.
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
  NSS_MODDIR="$MODDIR"
  export NSS_MODDIR
  # shellcheck disable=SC1091
  . "$MODDIR/bin/notif-lib.sh"
  nss_init_dirs
  if [ -f "$NSS_DATA_DIR/daemon.pid" ]; then
    pid=$(cat "$NSS_DATA_DIR/daemon.pid" 2>/dev/null)
    case "$pid" in
      ''|*[!0-9]*) ;;
      *) if nss_pid_is_scheduler "$pid"; then kill "$pid" 2>/dev/null; fi ;;
    esac
    rm -f "$NSS_DATA_DIR/daemon.pid"
  fi
  nss_restore_all
fi

# Bluetooth: вернуть медиа-управление перед удалением.
if [ -f "$MODDIR/bin/btctl" ]; then
  sh "$MODDIR/bin/btctl" restore >/dev/null 2>&1
fi

# Zram: выключить swap и вернуть системные ro.lmk.* (предупреждение в README).
if [ -f "$MODDIR/bin/zramctl" ]; then
  sh "$MODDIR/bin/zramctl" uninstall >/dev/null 2>&1
fi

rm -rf "$DATA_DIR"
