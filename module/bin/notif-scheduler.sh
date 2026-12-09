#!/system/bin/sh

SELF_DIR=$(dirname "$0")
SELF_DIR=$(cd "$SELF_DIR" 2>/dev/null && pwd)

. "$SELF_DIR/notif-lib.sh"
nss_init_dirs

cleanup() {
  nss_release_lock
  rm -f "$NSS_DATA_DIR/daemon.pid" 2>/dev/null
  nss_log "scheduler stopped"
}
trap cleanup EXIT
trap 'exit 0' HUP INT TERM

printf '%s\n' "$$" >"$NSS_DATA_DIR/daemon.pid" 2>/dev/null
printf '%s\n' '-1000' >/proc/self/oom_score_adj 2>/dev/null
nss_log "scheduler started (pid $$, api $(nss_api))"

if command -v getprop >/dev/null 2>&1; then
  i=0
  while [ "$(getprop sys.boot_completed 2>/dev/null)" != 1 ]; do
    i=$((i + 1))
    [ "$i" -ge 180 ] && break
    sleep 2
  done
  sleep 5
fi

sleep_to_next_minute() {
  sec=$(date +%S 2>/dev/null)
  case "$sec" in
    ''|*[!0-9]*) sleep 20; return 0 ;;
  esac
  sec=${sec#0}
  [ -z "$sec" ] && sec=0
  [ "$sec" -ge 60 ] && sec=0
  sleep $((60 - sec))
}

nss_log 'scheduler loop started (minute ticks)'
while :; do
  nss_tick
  sleep_to_next_minute
done
