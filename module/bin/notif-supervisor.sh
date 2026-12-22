#!/system/bin/sh
# notif-supervisor — POSIX sh wrapper around the mmctl multicall binary.
case "$0" in
  */*) SELF_DIR=${0%/*} ;;
  *) SELF_DIR=$(pwd) ;;
esac
SELF_DIR=$(cd "$SELF_DIR" 2>/dev/null && pwd)
NSS_MODDIR=$(cd "$SELF_DIR/.." 2>/dev/null && pwd)
export NSS_MODDIR
BIN=${MMCTL_BIN:-$NSS_MODDIR/bin/mmctl}
exec "$BIN" notif-supervisor "$@"
