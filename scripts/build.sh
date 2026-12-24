#!/bin/sh
# Собирает установочный zip Modules-Magisk-<version>.zip из каталога module/.
set -eu

if [ -d "$HOME/.cargo/bin" ]; then
  PATH="$HOME/.cargo/bin:$PATH"
  export PATH
fi

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
VERSION=${1:-$(sed -n 's/^version=//p' "$ROOT/module/module.prop" | head -n 1)}
VERSION_CODE=${2:-$(sed -n 's/^versionCode=//p' "$ROOT/module/module.prop" | head -n 1)}
[ -n "$VERSION" ] || { printf 'version not found in module/module.prop\n' >&2; exit 1; }

STAGE=$(mktemp -d)
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT INT TERM

cp -R "$ROOT/module/." "$STAGE/"
# Runtime icon cache (webroot/icons) is generated on device; never ship it.
rm -rf "$STAGE/webroot/icons"
sed "s/^version=.*/version=$VERSION/; s/^versionCode=.*/versionCode=$VERSION_CODE/" \
  "$STAGE/module.prop" >"$STAGE/module.prop.tmp"
mv "$STAGE/module.prop.tmp" "$STAGE/module.prop"

# --- mmctl: the single Rust backend ---
MMCTL_BIN=${MMCTL_BIN:-}
MMCTL_ALLOW_HOST=${MMCTL_ALLOW_HOST:-0}
if [ -z "$MMCTL_BIN" ] && [ -d "$ROOT/rust" ] && command -v cargo >/dev/null 2>&1; then
  MMCTL_TARGET=${MMCTL_TARGET:-aarch64-linux-android}
  if command -v rustup >/dev/null 2>&1 && rustup target list --installed 2>/dev/null | grep -qx "$MMCTL_TARGET"; then
    ( cd "$ROOT/rust" && cargo build --release --target "$MMCTL_TARGET" )
    MMCTL_BIN="$ROOT/rust/target/$MMCTL_TARGET/release/mmctl"
  else
    printf 'mmctl: target %s is not installed\n' "$MMCTL_TARGET" >&2
  fi
fi
if [ -z "$MMCTL_BIN" ] && [ "$MMCTL_ALLOW_HOST" = 1 ]; then
  for candidate in "$ROOT/rust/target/release/mmctl" "$ROOT/module/bin/mmctl"; do
    if [ -f "$candidate" ]; then
      MMCTL_BIN=$candidate
      printf 'mmctl: MMCTL_ALLOW_HOST=1, using %s (not an Android build)\n' "$MMCTL_BIN" >&2
      break
    fi
  done
fi
if [ -z "$MMCTL_BIN" ] || [ ! -f "$MMCTL_BIN" ]; then
  printf 'mmctl: no AArch64 binary; install the aarch64-linux-android target, set MMCTL_BIN, or use MMCTL_ALLOW_HOST=1 for a local smoke build\n' >&2
  exit 1
fi
if ! command -v python3 >/dev/null 2>&1; then
  printf 'mmctl: python3 is required to verify the ELF header\n' >&2
  exit 1
fi
if ! python3 - "$MMCTL_BIN" <<'PY'
import struct
import sys

with open(sys.argv[1], 'rb') as handle:
    header = handle.read(20)
if len(header) < 20 or header[:4] != b'\x7fELF':
    sys.exit(1)
if header[4] != 2:
    sys.exit(1)
endian = '<' if header[5] == 1 else '>'
machine = struct.unpack_from(endian + 'H', header, 18)[0]
sys.exit(0 if machine == 183 else 1)
PY
then
  if [ "$MMCTL_ALLOW_HOST" = 1 ]; then
    printf 'mmctl: warning: %s is not an AArch64 ELF (MMCTL_ALLOW_HOST=1)\n' "$MMCTL_BIN" >&2
  else
    printf 'mmctl: %s is not an AArch64 ELF\n' "$MMCTL_BIN" >&2
    exit 1
  fi
fi
cp "$MMCTL_BIN" "$STAGE/bin/mmctl"

find "$STAGE" -type d -exec chmod 0755 {} +
find "$STAGE" -type f -exec chmod 0644 {} +
chmod 0755 "$STAGE"/*.sh "$STAGE/bin/mmctl" "$STAGE/bin/hostsctl" "$STAGE/bin/taskctl" "$STAGE/bin/diagctl" "$STAGE/bin/icon-boot.sh" "$STAGE/bin/dns-cleanup.sh" \
  "$STAGE/bin/notif-ctl.sh" "$STAGE/bin/notif-scheduler.sh" "$STAGE/bin/notif-supervisor.sh" "$STAGE/bin/btctl" "$STAGE/bin/zramctl" 2>/dev/null || true

# --- real app icons helper (dex) ---
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}
ANDROID_JAR=${ANDROID_JAR:-$(ls "$SDK"/platforms/android-*/android.jar 2>/dev/null | sort -V | tail -n 1)}
D8_BIN=${D8_BIN:-$(ls "$SDK"/build-tools/*/d8 2>/dev/null | sort -V | tail -n 1)}
if [ -n "$ANDROID_JAR" ] && [ -n "$D8_BIN" ] && command -v javac >/dev/null 2>&1; then
  _dex=$(mktemp -d)
  if javac -source 8 -target 8 -cp "$ANDROID_JAR" -d "$_dex/classes" "$ROOT/tools/AppIcons.java" >"$_dex/javac.log" 2>&1 \
     && "$D8_BIN" --lib "$ANDROID_JAR" --min-api 26 --output "$_dex" "$_dex/classes/com/modulesmagisk/AppIcons.class" >"$_dex/d8.log" 2>&1 \
     && [ -f "$_dex/classes.dex" ]; then
    cp "$_dex/classes.dex" "$STAGE/bin/appicons.dex"
    chmod 0644 "$STAGE/bin/appicons.dex"
    echo "appicons.dex: built"
  else
    echo "appicons.dex: skipped (compile failed)" >&2
    sed -n '1,25p' "$_dex/javac.log" >&2 2>/dev/null || true
    sed -n '1,25p' "$_dex/d8.log" >&2 2>/dev/null || true
  fi
  rm -rf "$_dex"
else
  echo "appicons.dex: skipped (no Android SDK/javac)" >&2
fi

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
