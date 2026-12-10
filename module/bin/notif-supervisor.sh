#!/system/bin/sh
# Keeps notif-scheduler.sh alive. If the scheduler exits (OOM, crash), restart it.
case "$0" in
  */*) SELF_DIR=${0%/*} ;;
  *) SELF_DIR=$(pwd) ;;
esac
SELF_DIR=$(cd "$SELF_DIR" 2>/dev/null && pwd)
MODDIR=$(cd "$SELF_DIR/.." 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk/notifications
mkdir -p "$DATA_DIR" 2>/dev/null
chmod 700 "$DATA_DIR" 2>/dev/null
SUP_PID="$DATA_DIR/supervisor.pid"
printf '%s\n' "$$" >"$SUP_PID" 2>/dev/null
trap 'rm -f "$SUP_PID" 2>/dev/null; exit 0' TERM INT

while :; do
  sh "$MODDIR/bin/notif-scheduler.sh" >>"$DATA_DIR/scheduler.log" 2>&1
  sleep 5
done
