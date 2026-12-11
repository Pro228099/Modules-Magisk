#!/system/bin/sh
# One-shot migration from the removed Private DNS subsystem.
# Stops the old daemon and restores the saved Private DNS setting.
set -u

DNS_DIR=${DNS_DATA_DIR:-/data/adb/modules_magisk/dns}
STATE=${DNS_STATE_FILE:-$DNS_DIR/state}
PROC_DIR=${DNS_PROC_DIR:-/proc}
SETTINGS_BIN=${DNS_SETTINGS_BIN:-settings}
KILL_BIN=${DNS_KILL_BIN:-kill}

kill_pid_file() {
  _f=$1
  [ -f "$_f" ] || return 0
  _pid=$(cat "$_f" 2>/dev/null)
  case "$_pid" in
    ''|*[!0-9]*) rm -f "$_f"; return 0 ;;
  esac
  if [ -r "$PROC_DIR/$_pid/cmdline" ]; then
    _cmd=$(tr '\000' ' ' <"$PROC_DIR/$_pid/cmdline" 2>/dev/null)
    case "$_cmd" in
      *dns-common.sh*|*dnsctl*|*logcat*Vpn*)
        "$KILL_BIN" "$_pid" 2>/dev/null
        sleep 1 2>/dev/null || true
        "$KILL_BIN" -9 "$_pid" 2>/dev/null
        ;;
    esac
  fi
  rm -f "$_f"
}

for _f in "$DNS_DIR"/*.pid; do
  [ -f "$_f" ] && kill_pid_file "$_f"
done

if [ -f "$STATE" ] && grep -q '^managed=1' "$STATE" 2>/dev/null; then
  _mode=$(sed -n 's/^mode=//p' "$STATE" 2>/dev/null | head -n 1)
  _spec=$(sed -n 's/^specifier=//p' "$STATE" 2>/dev/null | head -n 1)
  case "$_mode" in
    off|opportunistic|hostname)
      _failed=0
      "$SETTINGS_BIN" put global private_dns_mode "$_mode" 2>/dev/null || _failed=1
      "$SETTINGS_BIN" put global private_dns_specifier "$_spec" 2>/dev/null || _failed=1
      if [ "$_failed" = 1 ]; then
        printf 'restore failed; keeping state for retry\n' >&2
        exit 1
      fi
      ;;
  esac
fi

rm -rf "$DNS_DIR"
printf 'ok\n'
