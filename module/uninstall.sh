#!/system/bin/sh
# Удаление модуля: останавливаем демоны и возвращаем настройки.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk

# Private DNS: остановить демон и вернуть прежнюю настройку.
if [ -f "$MODDIR/bin/dns-common.sh" ]; then
  # shellcheck disable=SC1091
  . "$MODDIR/bin/dns-common.sh"
  stop_daemon
  load_config
  if [ "$RESTORE_ON_EXIT" = true ]; then
    restore_dns
  fi
fi

# Уведомления: остановить планировщик и вернуть DND/звонок.
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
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

rm -rf "$DATA_DIR"
