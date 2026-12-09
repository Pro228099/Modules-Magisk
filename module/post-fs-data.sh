#!/system/bin/sh
# Восстанавливаем systemless hosts после перезагрузки, если его удалили.
MODDIR=${0%/*}
[ -f "$MODDIR/bin/hostsctl" ] && sh "$MODDIR/bin/hostsctl" ensure >/dev/null 2>&1
exit 0
