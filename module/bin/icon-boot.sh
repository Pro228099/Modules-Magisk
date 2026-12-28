#!/system/bin/sh
# Generate application icon PNGs for the WebUI. Safe to run from service.sh
# (waits for boot) or from taskctl (--now); detached by the caller.
set -u

case "$0" in
  */*) SELF_DIR=${0%/*} ;;
  *) SELF_DIR=$(pwd) ;;
esac
MODDIR=$(cd "$SELF_DIR/.." 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

ICON_DIR=$MODDIR/webroot/icons
DEX=$MODDIR/bin/appicons.dex
LOG=$ICON_DIR/.log

[ -f "$DEX" ] || exit 0
AP=$(command -v app_process 2>/dev/null || command -v app_process64 2>/dev/null)
[ -n "$AP" ] || exit 0
mkdir -p "$ICON_DIR" 2>/dev/null || exit 0
find "$ICON_DIR" -maxdepth 1 -name '*.tmp' -mmin +60 -delete 2>/dev/null || true

LOCK=$ICON_DIR/.lock
BOOT_ID_FILE=${MM_BOOT_ID_FILE:-/proc/sys/kernel/random/boot_id}
icon_boot_id() {
  _id=
  [ -f "$BOOT_ID_FILE" ] && read -r _id <"$BOOT_ID_FILE" 2>/dev/null
  printf '%s\n' "$_id"
}
# Wait a little for a holder to publish its pid before breaking a lock: a
# second extractor that ran between mkdir and the pid write used to win the
# race. A lock from a previous boot is stale even if its pid is alive.
acquire_icon_lock() {
  i=0
  pidless=0
  broke=0
  while ! mkdir "$LOCK" 2>/dev/null; do
    [ -d "$LOCK" ] || return 1
    _cur=$(icon_boot_id)
    _saved=$(cat "$LOCK/boot_id" 2>/dev/null)
    if [ -n "$_cur" ] && [ -n "$_saved" ] && [ "$_cur" != "$_saved" ]; then
      [ "$broke" = 1 ] && return 1
      broke=1
      rm -rf "$LOCK" 2>/dev/null
      i=0
      pidless=0
      continue
    fi
    _lp=$(cat "$LOCK/pid" 2>/dev/null)
    case "$_lp" in
      ''|*[!0-9]*)
        pidless=$((pidless + 1))
        if [ "$pidless" -ge 30 ]; then
          [ "$broke" = 1 ] && return 1
          broke=1
          rm -rf "$LOCK" 2>/dev/null
          i=0
          pidless=0
          continue
        fi
        ;;
      *)
        pidless=0
        kill -0 "$_lp" 2>/dev/null && return 1
        rm -rf "$LOCK" 2>/dev/null
        i=0
        continue
        ;;
    esac
    i=$((i + 1))
    [ "$i" -ge 30 ] && return 1
    sleep 0.2 2>/dev/null || sleep 1
  done
  printf '%s\n' "$$" >"$LOCK/pid" 2>/dev/null
  _cur=$(icon_boot_id)
  [ -n "$_cur" ] && printf '%s\n' "$_cur" >"$LOCK/boot_id" 2>/dev/null
  return 0
}
acquire_icon_lock || exit 0
trap 'rm -rf "$LOCK" 2>/dev/null' 0 1 2 15

if [ "${1:-}" != "--now" ]; then
  i=0
  while [ "$(getprop sys.boot_completed 2>/dev/null)" != "1" ] && [ "$i" -lt 90 ]; do
    sleep 2
    i=$((i + 1))
  done
  sleep 5
fi

MARKER=$ICON_DIR/.last
NOW=$(date +%s 2>/dev/null)
LAST=$(cat "$MARKER" 2>/dev/null)
case "$NOW" in ''|*[!0-9]*) NOW=0 ;; esac
case "$LAST" in ''|*[!0-9]*) LAST=0 ;; esac
[ $((NOW - LAST)) -le 600 ] && exit 0

if [ -f "$LOG" ]; then
  SIZE=$(wc -c <"$LOG" 2>/dev/null | tr -d ' ')
  case "$SIZE" in ''|*[!0-9]*) SIZE=0 ;; esac
  [ "$SIZE" -gt 65536 ] && mv "$LOG" "$LOG.1" 2>/dev/null
fi

printf '%s start ap=%s\n' "$(date '+%Y-%m-%d %H:%M:%S' 2>/dev/null)" "$AP" >>"$LOG" 2>/dev/null
if CLASSPATH="$DEX" "$AP" /system/bin com.modulesmagisk.AppIcons "$ICON_DIR" >>"$LOG" 2>&1; then
  # Only a finished run starts the 10-minute cooldown, so a crash can retry.
  printf '%s\n' "$NOW" >"$MARKER" 2>/dev/null
fi
find "$ICON_DIR" -maxdepth 1 -name '*.png' -mtime +30 -delete 2>/dev/null || true
COUNT=$(find "$ICON_DIR" -maxdepth 1 -name '*.png' 2>/dev/null | wc -l | tr -d ' ')
printf '%s done count=%s\n' "$(date '+%Y-%m-%d %H:%M:%S' 2>/dev/null)" "$COUNT" >>"$LOG" 2>/dev/null
