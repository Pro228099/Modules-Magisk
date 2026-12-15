#!/system/bin/sh
# late_start service: запускает планировщик уведомлений и миграцию Private DNS.

case "$0" in
  */*) MODDIR=${0%/*} ;;
  *) MODDIR=$(pwd) ;;
esac
MODDIR=$(cd "$MODDIR" 2>/dev/null && pwd)
[ -n "$MODDIR" ] || MODDIR=/data/adb/modules/modules_magisk

DATA_DIR=/data/adb/modules_magisk
mkdir -p "$DATA_DIR/notifications" "$DATA_DIR/dns" 2>/dev/null

# --- Bluetooth: применить настройку сразу, не дожидаясь DNS-ожидания ---
if [ -f "$MODDIR/bin/btctl" ]; then
  sh "$MODDIR/bin/btctl" apply --no-restart >/dev/null 2>&1
fi

# --- Migration: stop the removed Private DNS daemon and restore its setting ---
if [ -f "$MODDIR/bin/dns-cleanup.sh" ]; then
  sh "$MODDIR/bin/dns-cleanup.sh" >/dev/null 2>&1
fi

# --- App icons for the task manager / debloater (background, once per boot) ---
if [ -f "$MODDIR/bin/appicons.dex" ]; then
  (
    i=0
    while [ "$(getprop sys.boot_completed 2>/dev/null)" != "1" ] && [ "$i" -lt 90 ]; do
      sleep 2
      i=$((i + 1))
    done
    sleep 5
    _ap=$(command -v app_process 2>/dev/null || command -v app_process64 2>/dev/null)
    [ -n "$_ap" ] || exit 0
    mkdir -p "$MODDIR/webroot/icons" 2>/dev/null || exit 0
    _marker="$MODDIR/webroot/icons/.last"
    _now=$(date +%s 2>/dev/null)
    _last=$(cat "$_marker" 2>/dev/null)
    case "$_now" in ''|*[!0-9]*) _now=0 ;; esac
    case "$_last" in ''|*[!0-9]*) _last=0 ;; esac
    [ $((_now - _last)) -le 600 ] && exit 0
    printf '%s\n' "$_now" >"$_marker" 2>/dev/null
    CLASSPATH="$MODDIR/bin/appicons.dex" "$_ap" /system/bin com.modulesmagisk.AppIcons "$MODDIR/webroot/icons" >/dev/null 2>&1
  ) &
fi

# --- Уведомления: планировщик тихого режима ---
if [ -f "$MODDIR/bin/notif-lib.sh" ]; then
  (
    # shellcheck disable=SC1091
    . "$MODDIR/bin/notif-lib.sh"
    nss_init_dirs
    NSS_MODDIR="$MODDIR"
    export NSS_MODDIR
    if [ "$(nss_is_enabled)" = 1 ]; then
      nss_start_daemon
    fi
  )
fi

