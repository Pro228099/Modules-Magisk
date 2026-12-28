#!/system/bin/sh
# Удаление модуля: останавливаем демоны и возвращаем настройки.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=${MODULES_MAGISK_DATA_DIR:-/data/adb/modules_magisk}

# Private DNS (removed subsystem): stop the old daemon and restore its setting.
dns_failed=0
if [ -f "$MODDIR/bin/dns-cleanup.sh" ]; then
  sh "$MODDIR/bin/dns-cleanup.sh" >/dev/null 2>&1 || dns_failed=1
fi

# Уведомления: остановить планировщик и вернуть DND/звонок.
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
  NSS_MODDIR="$MODDIR"
  export NSS_MODDIR
  # shellcheck disable=SC1091
  . "$MODDIR/bin/notif-lib.sh"
  # notif-lib.sh disables globbing; re-enable it so the data cleanup below
  # expands "$DATA_DIR"/* instead of iterating over literal paths.
  set +f
  nss_init_dirs
  nss_stop_daemon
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

# Hosts: убрать маркерные блоки и пометить наш hosts-модуль на удаление.
if [ -f "$MODDIR/bin/hostsctl" ]; then
  sh "$MODDIR/bin/hostsctl" uninstall >/dev/null 2>&1
fi

# Задачи: вернуть отключённые приложения и автозапуск.
if [ -f "$MODDIR/bin/taskctl" ]; then
  sh "$MODDIR/bin/taskctl" restore-all >/dev/null 2>&1
fi

if [ "$dns_failed" = 1 ] && [ -d "$DATA_DIR/dns" ]; then
  # Keep dns/ so the restore can be retried; remove everything else.
  for _entry in "$DATA_DIR"/* "$DATA_DIR"/.[!.]* "$DATA_DIR"/..?*; do
    [ -e "$_entry" ] || [ -L "$_entry" ] || continue
    [ "$_entry" = "$DATA_DIR/dns" ] && continue
    rm -rf "$_entry"
  done
else
  rm -rf "$DATA_DIR"
fi
