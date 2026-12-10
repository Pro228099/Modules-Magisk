#!/system/bin/sh

SELF_DIR=$(dirname "$0")
SELF_DIR=$(cd "$SELF_DIR" 2>/dev/null && pwd)
NSS_MODDIR=$(cd "$SELF_DIR/.." 2>/dev/null && pwd)
export NSS_MODDIR

. "$SELF_DIR/notif-lib.sh"
nss_init_dirs

case "${1:-tick}" in
  tick)
    nss_tick
    ;;
  status)
    nss_status
    ;;
  restore)
    nss_restore_all
    ;;
  enable)
    nss_set_enabled 1
    ;;
  disable)
    nss_set_enabled 0
    ;;
  set-enabled)
    nss_set_enabled "${2:-1}"
    ;;
  log)
    nss_log_tail "${2:-200}"
    ;;
  version)
    nss_version
    ;;
  *)
    printf 'usage: ctl.sh tick|status|restore|enable|disable|log|version\n' >&2
    exit 2
    ;;
esac
