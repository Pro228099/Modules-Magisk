#!/bin/sh
# Собирает установочный zip Modules-Magisk-<version>.zip из каталога module/.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
VERSION=${1:-$(sed -n 's/^version=//p' "$ROOT/module/module.prop" | head -n 1)}
VERSION_CODE=${2:-$(sed -n 's/^versionCode=//p' "$ROOT/module/module.prop" | head -n 1)}
[ -n "$VERSION" ] || { printf 'version not found in module/module.prop\n' >&2; exit 1; }

STAGE=$(mktemp -d)
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT INT TERM

cp -R "$ROOT/module/." "$STAGE/"
sed "s/^version=.*/version=$VERSION/; s/^versionCode=.*/versionCode=$VERSION_CODE/" \
  "$STAGE/module.prop" >"$STAGE/module.prop.tmp"
mv "$STAGE/module.prop.tmp" "$STAGE/module.prop"

find "$STAGE" -type d -exec chmod 0755 {} +
find "$STAGE" -type f -exec chmod 0644 {} +
chmod 0755 "$STAGE"/*.sh "$STAGE/bin/hostsctl" "$STAGE/bin/taskctl" "$STAGE/bin/diagctl" "$STAGE/bin/dns-cleanup.sh" \
  "$STAGE/bin/notif-ctl.sh" "$STAGE/bin/notif-scheduler.sh" "$STAGE/bin/notif-supervisor.sh" "$STAGE/bin/btctl" 2>/dev/null || true

mkdir -p "$ROOT/dist"
OUT="$ROOT/dist/Modules-Magisk-$VERSION.zip"
rm -f "$OUT"

if command -v zip >/dev/null 2>&1; then
  ( cd "$STAGE" && zip -qr "$OUT" . -x '.*' -x '*/.*' )
else
  python3 - "$STAGE" "$OUT" <<'PY'
import os
import sys
import zipfile

stage, out = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as zf:
    for root, dirs, files in os.walk(stage):
        dirs[:] = sorted(d for d in dirs if not d.startswith('.') and d != '__pycache__')
        files.sort()
        for name in files:
            if name.startswith('.') or name in ('Thumbs.db', 'desktop.ini'):
                continue
            path = os.path.join(root, name)
            arc = os.path.relpath(path, stage)
            info = zipfile.ZipInfo(arc)
            info.external_attr = ((os.stat(path).st_mode & 0o777) | 0o100000) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            with open(path, 'rb') as src:
                zf.writestr(info, src.read())
PY
fi

[ -f "$OUT" ] || { printf 'build failed: %s missing\n' "$OUT" >&2; exit 1; }
printf '%s\n' "$OUT"
