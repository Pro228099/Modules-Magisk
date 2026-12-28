#!/system/bin/sh
# Кнопка Action в Magisk / KernelSU / APatch: показывает статус Hosts,
# Notifications и Bluetooth и применяет расписание прямо сейчас.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

VERSION=$(sed -n 's/^version=//p' "$MODDIR/module.prop" 2>/dev/null | head -n 1)
printf 'Modules Magisk %s\n\n' "${VERSION:-}"

printf '== Hosts ==\n'
sh "$MODDIR/bin/hostsctl" status 2>&1

printf '\n== Notifications ==\n'
sh "$MODDIR/bin/notif-ctl.sh" status 2>&1

printf '\n== Tasks ==\n'
if [ -f "$MODDIR/bin/taskctl" ]; then
  sh "$MODDIR/bin/taskctl" version 2>&1
  sh "$MODDIR/bin/taskctl" icons 2>&1
fi

printf '\n== Bluetooth ==\n'
sh "$MODDIR/bin/btctl" status 2>&1

printf '\n== Zram ==\n'
sh "$MODDIR/bin/zramctl" status 2>&1

printf '\n== Applying ==\n'
sh "$MODDIR/bin/notif-ctl.sh" tick 2>&1
