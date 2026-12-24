#!/system/bin/sh
# Установщик Magisk / KernelSU / APatch для объединённого модуля.
export SKIPUNZIP=0

if ! command -v ui_print >/dev/null 2>&1; then
  ui_print() { printf '%s\n' "$*"; }
fi

# The Rust backend is built for aarch64 only. Stop before creating any dirs.
ABI=$(getprop ro.product.cpu.abi 2>/dev/null)
if [ -z "$ABI" ]; then
  ABI_LIST=$(getprop ro.product.cpu.abilist 2>/dev/null)
  case "$ABI_LIST" in
    *arm64-v8a*) ABI=arm64-v8a ;;
  esac
fi
if [ "$ABI" != "arm64-v8a" ]; then
  ui_print "! Только arm64 (aarch64): 32-битные устройства не поддерживаются"
  ui_print "! arm64 only: 32-bit devices are not supported"
  if command -v abort >/dev/null 2>&1; then
    abort
  else
    exit 1
  fi
fi

# Module managers do not enforce minApi, so check Android 8 (API 26) here.
SDK=$(getprop ro.build.version.sdk 2>/dev/null)
case "$SDK" in
  ''|*[!0-9]*) ;;
  *)
    if [ "$SDK" -lt 26 ]; then
      ui_print "! Только Android 8+ (API 26): обнаружен API $SDK"
      ui_print "! Android 8+ (API 26) is required: found API $SDK"
      if command -v abort >/dev/null 2>&1; then
        abort
      else
        exit 1
      fi
    fi
    ;;
esac

DATA_DIR=${MODULES_MAGISK_DATA_DIR:-/data/adb/modules_magisk}

ui_print "- Modules Magisk"
ui_print "- Android API $(getprop ro.build.version.sdk 2>/dev/null)"

if command -v set_perm_recursive >/dev/null 2>&1; then
  set_perm_recursive "$MODPATH/bin" 0 0 0755 0755
  set_perm_recursive "$MODPATH/webroot" 0 0 0755 0644
fi
if command -v set_perm >/dev/null 2>&1; then
  for f in action.sh service.sh post-fs-data.sh uninstall.sh customize.sh; do
    [ -f "$MODPATH/$f" ] && set_perm "$MODPATH/$f" 0 0 0755
  done
  set_perm "$MODPATH/bt.conf" 0 0 0644
  set_perm "$MODPATH/zram.conf" 0 0 0644
fi

mkdir -p "$DATA_DIR" "$DATA_DIR/hosts" "$DATA_DIR/notifications" "$DATA_DIR/bluetooth" "$DATA_DIR/zram" 2>/dev/null
chmod 700 "$DATA_DIR" 2>/dev/null

if [ -f "$MODPATH/bin/dns-cleanup.sh" ]; then
  sh "$MODPATH/bin/dns-cleanup.sh" >/dev/null 2>&1
fi

if [ ! -f "$DATA_DIR/bluetooth/bt.conf" ]; then
  cp "$MODPATH/bt.conf" "$DATA_DIR/bluetooth/bt.conf" 2>/dev/null
  chmod 600 "$DATA_DIR/bluetooth/bt.conf" 2>/dev/null
  ui_print "- Bluetooth config: $DATA_DIR/bluetooth/bt.conf"
else
  ui_print "- Сохранён прежний конфиг Bluetooth"
fi

if [ ! -f "$DATA_DIR/zram/zram.conf" ]; then
  cp "$MODPATH/zram.conf" "$DATA_DIR/zram/zram.conf" 2>/dev/null
  chmod 600 "$DATA_DIR/zram/zram.conf" 2>/dev/null
  ui_print "- Zram config: $DATA_DIR/zram/zram.conf"
else
  ui_print "- Сохранён прежний конфиг Zram"
fi

if sh "$MODPATH/bin/hostsctl" ensure >/dev/null 2>&1; then
  ui_print "- systemless hosts готов"
else
  ui_print "! Не удалось подготовить systemless hosts — создайте его кнопкой в WebUI"
fi

for old in hosts_magisk notifications_scheduler private_dns_auto_toggle; do
  if [ -d "/data/adb/modules/$old" ] && [ ! -f "/data/adb/modules/$old/remove" ]; then
    ui_print "! Найден старый модуль: $old"
    ui_print "! Удалите его в менеджере, иначе будут работать два демона"
  fi
done

ui_print "- Откройте модуль в KsuWebUI (шесть вкладок: Hosts, Уведомления, Задачи, Zram, Bluetooth, Деблоат)"
ui_print "- Перезагрузите устройство"
