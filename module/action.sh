#!/system/bin/sh
# Кнопка Action в Magisk / KernelSU / APatch: показывает статус всех трёх
# подсистем и применяет расписание/DNS прямо сейчас.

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

printf '\n== Private DNS ==\n'
sh "$MODDIR/bin/dnsctl" status 2>&1

printf '\n== Bluetooth ==\n'
sh "$MODDIR/bin/btctl" status 2>&1

printf '\n== Applying ==\n'
sh "$MODDIR/bin/notif-ctl.sh" tick 2>&1
sh "$MODDIR/bin/dnsctl" run 2>&1
