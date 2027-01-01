#!/system/bin/sh
# Восстанавливаем systemless hosts после перезагрузки, если его удалили.
case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk
[ -f "$MODDIR/bin/hostsctl" ] && sh "$MODDIR/bin/hostsctl" ensure >/dev/null 2>&1
# Bluetooth: применяем блокировку AVRCP до старта Bluetooth (без setprop!).
[ -f "$MODDIR/bin/btctl" ] && sh "$MODDIR/bin/btctl" apply --no-restart >/dev/null 2>&1
# LMKD: выставляем ослабленные ro.lmk.* до старта lmkd (если включено).
[ -f "$MODDIR/bin/zramctl" ] && sh "$MODDIR/bin/zramctl" lmkd-apply --boot >/dev/null 2>&1
exit 0
