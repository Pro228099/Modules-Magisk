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

backoff=5
while :; do
  started=$(date +%s 2>/dev/null)
  case "$started" in ''|*[!0-9]*) started=0 ;; esac
  sh "$MODDIR/bin/notif-scheduler.sh" >>"$DATA_DIR/scheduler.log" 2>&1
  ended=$(date +%s 2>/dev/null)
  case "$ended" in ''|*[!0-9]*) ended=0 ;; esac
  if [ "$started" -gt 0 ] && [ "$ended" -gt 0 ] && [ $((ended - started)) -ge 60 ]; then
    backoff=5
  else
    backoff=$((backoff * 2))
    [ "$backoff" -gt 300 ] && backoff=300
  fi
  sleep "$backoff"
done
