#!/bin/sh
# Тесты hostsctl на временном дереве (без root и без реального /system).
set -u

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
CTL=$ROOT/module/bin/hostsctl
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

export HOSTS_ADB_DIR="$TMP/data/adb"
export HOSTS_SYS_HOSTS="$TMP/system/etc/hosts"
export HOSTS_NO_MOUNT=1

mkdir -p "$TMP/system/etc"
printf '127.0.0.1 localhost\n::1 localhost\n' > "$HOSTS_SYS_HOSTS"

PASS=0
FAIL=0

ok() { PASS=$((PASS + 1)); }
bad() { FAIL=$((FAIL + 1)); printf 'FAIL: %s\n' "$1"; }
eq() { if [ "$1" = "$2" ]; then ok; else bad "$3: got [$1] want [$2]"; fi; }
has() { if printf '%s' "$1" | grep -qF -- "$2"; then ok; else bad "$3: missing [$2]"; fi; }
hasnt() { if printf '%s' "$1" | grep -qF -- "$2"; then bad "$3: unexpected [$2]"; else ok; fi; }
ctl() { sh "$CTL" "$@"; }
jget() { printf '%s' "$1" | python3 -c 'import sys,json; print(json.load(sys.stdin)[sys.argv[1]])' "$2"; }

# --- ensure ---
out=$(ctl ensure)
eq "$out" "$TMP/data/adb/modules/hosts/system/etc/hosts" "ensure path"
if [ -f "$out" ]; then ok; else bad "ensure creates hosts file"; fi
if [ -f "$TMP/data/adb/modules/hosts/module.prop" ]; then ok; else bad "ensure creates module.prop"; fi
eq "$(cat "$out")" "$(cat "$HOSTS_SYS_HOSTS")" "ensure copies base hosts"
eq "$(ctl ensure)" "$out" "ensure is idempotent"

st=$(ctl status)
eq "$(jget "$st" exists)" 1 "status exists"
eq "$(jget "$st" blocked)" 0 "status blocked=0"
eq "$(jget "$st" mapped)" 0 "status mapped=0"
eq "$(jget "$st" foreign)" 0 "status foreign=0 on a fresh copy"
eq "$(jget "$st" live)" 1 "status live on fresh copy"
eq "$(jget "$st" provider)" magisk "status provider"

file=$(ctl path)
eq "$file" "$out" "path matches ensure"

# --- блокировка ---
ctl add block "Ads.Example.COM" >/dev/null
eq "$(ctl list)" "$(printf 'B\t0.0.0.0\tads.example.com')" "list after block"
has "$(cat "$file")" "# >>> modules_magisk >>>" "begin marker"
has "$(cat "$file")" "# <<< modules_magisk <<<" "end marker"
has "$(cat "$file")" "0.0.0.0 ads.example.com" "block entry written"
has "$(cat "$file")" "127.0.0.1 localhost" "base content preserved"
eq "$(jget "$(ctl status)" live)" 0 "not live after edit"

ino_before=$(stat -c %i "$file")
ctl add block tracker.example.org >/dev/null
eq "$(stat -c %i "$file")" "$ino_before" "inode preserved on write"

ctl add block ADS.EXAMPLE.COM >/dev/null
eq "$(ctl list | grep -c 'ads.example.com')" 1 "dedupe is case-insensitive"

# --- перенаправление ---
ctl add map 10.0.0.5 nas.example.lan >/dev/null
has "$(ctl list)" "$(printf 'M\t10.0.0.5\tnas.example.lan')" "map entry"

ctl add map 192.168.1.2 ads.example.com >/dev/null
hasnt "$(ctl list)" "$(printf 'B\t0.0.0.0\tads.example.com')" "block removed when moved"
has "$(ctl list)" "$(printf 'M\t192.168.1.2\tads.example.com')" "moved to map"
eq "$(ctl list | grep -c 'ads.example.com')" 1 "single entry after move"

ctl add map "::1" v6.example.com >/dev/null
has "$(ctl list)" "$(printf 'M\t::1\tv6.example.com')" "ipv6 map entry"
ctl add map "::" block6.example.com >/dev/null
has "$(ctl list)" "$(printf 'B\t::\tblock6.example.com')" "ipv6 block classified"

# --- нормализация ---
ctl add block "https://Example.com:8080/path?q=1" >/dev/null
has "$(ctl list)" "$(printf 'B\t0.0.0.0\texample.com')" "url normalized"
ctl add block "*.wild.example.com" >/dev/null
has "$(ctl list)" "$(printf 'B\t0.0.0.0\twild.example.com')" "leading *. stripped"

# --- валидация ---
if ctl add block "not a domain" >/dev/null 2>&1; then bad "invalid domain accepted"; else ok; fi
if ctl add block "a*.example.com" >/dev/null 2>&1; then bad "inner wildcard accepted"; else ok; fi
if ctl add map "999.1.1.1" x.example.com >/dev/null 2>&1; then bad "invalid ip accepted"; else ok; fi
if ctl add map "1.2.3.4" "" >/dev/null 2>&1; then bad "empty domain accepted"; else ok; fi
if ctl add map "1.2.3.4" "bad_domain" >/dev/null 2>&1; then bad "no-dot domain accepted"; else ok; fi

# --- поддомены ---
ctl add block-subs subs.example.com >/dev/null
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tsubs.example.com')" "subs base"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\twww.subs.example.com')" "subs www"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tapi.subs.example.com')" "subs api"
eq "$(ctl list | grep -c 'subs.example.com')" 84 "subs adds 84 entries"
ctl add block-subs subs.example.com >/dev/null
eq "$(ctl list | grep -c 'subs.example.com')" 84 "subs idempotent"
ctl add map 10.9.9.9 move.example.com >/dev/null
ctl add block-subs move.example.com >/dev/null
hasnt "$(ctl list)" "$(printf 'M\t10.9.9.9\tmove.example.com')" "subs replaces map"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tmove.example.com')" "subs blocks base"

# --- удаление ---
ctl remove nas.example.lan >/dev/null
hasnt "$(ctl list)" "nas.example.lan" "remove deletes entry"

# --- импорт ---
b64=$(printf 'one.example.com\ntwo.example.com\nbad_domain\n' | base64 | tr -d '\n')
out=$(ctl import block "$b64")
has "$out" "added=2" "import block added count"
has "$out" "skipped=1" "import block skipped count"
has "$(ctl list)" "one.example.com" "import one"
has "$(ctl list)" "two.example.com" "import two"
out=$(ctl import block "$b64")
has "$out" "added=0" "import block dedupe"

# Import accepts both "domain" and "ip domain" lines, ignores comments and junk.
b64=$(printf '# comment\n0.0.0.0 three.example.com\n:: four.example.com\nfive.example.com\nbad_domain\n0.0.0.0\n' | base64 | tr -d '\n')
out=$(ctl import block "$b64")
has "$out" "added=3" "import block ip-domain added"
has "$out" "skipped=2" "import block ip-domain skipped"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tthree.example.com')" "import block from 0.0.0.0"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tfour.example.com')" "import block from ipv6"
has "$(ctl list)" "five.example.com" "import block plain still works"

b64=$(printf '10.0.0.9 a.example.net\n10.0.0.10 b.example.net\n' | base64 | tr -d '\n')
out=$(ctl import map "$b64")
has "$out" "added=2" "import map count"
has "$(ctl list)" "$(printf 'M\t10.0.0.9\ta.example.net')" "import map entry"

# Multi-host map lines import every host after the IP, like block lines do.
b64=$(printf '10.0.0.11 mh1.example.org mh2.example.org\n' | base64 | tr -d '\n')
out=$(ctl import map "$b64")
has "$out" "added=2" "import map multi-host added"
has "$(ctl list)" "$(printf 'M\t10.0.0.11\tmh1.example.org')" "import map multi-host first"
has "$(ctl list)" "$(printf 'M\t10.0.0.11\tmh2.example.org')" "import map multi-host second"
b64=$(printf '10.0.0.12\n' | base64 | tr -d '\n')
out=$(ctl import map "$b64")
has "$out" "added=0" "import map bare ip adds nothing"
has "$out" "skipped=1" "import map bare ip skipped"

# Multi-host block lines import every host, not just the first one.
b64=$(printf '0.0.0.0 mh1.example.net mh2.example.net\nmh3.example.net mh4.example.net\n0.0.0.0 dup.example.net dup.example.net\n' | base64 | tr -d '\n')
out=$(ctl import block "$b64")
has "$out" "added=5" "import multi-host added"
has "$out" "skipped=1" "import multi-host dedupe skipped"
has "$(ctl list)" "mh1.example.net" "import multi-host first"
has "$(ctl list)" "mh2.example.net" "import multi-host second"
has "$(ctl list)" "mh3.example.net" "import multi-host plain first"
has "$(ctl list)" "mh4.example.net" "import multi-host plain second"
eq "$(ctl list | grep -c 'dup.example.net')" 1 "import multi-host duplicate once"

# --- записи вне маркеров: старый модуль hosts_magisk, AdAway, ручная правка ---
ctl add block managed.example.com >/dev/null
before_blocked=$(jget "$(ctl status)" blocked)
before_mapped=$(jget "$(ctl status)" mapped)
printf '10.0.0.1 foreign-a.example.com\n0.0.0.0 foreign-b.example.com\n# 0.0.0.0 commented.example.com\n' >> "$file"
eq "$(jget "$(ctl status)" foreign)" 2 "status counts records outside the markers"
hasnt "$(ctl list)" "foreign-a.example.com" "list hides foreign records before adopt"
eq "$(ctl adopt)" "adopted=2" "adopt reports the imported count"
eq "$(jget "$(ctl status)" foreign)" 0 "foreign is zero after adopt"
has "$(ctl list)" "$(printf 'M\t10.0.0.1\tforeign-a.example.com')" "adopt keeps a redirect"
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tforeign-b.example.com')" "adopt blocks a 0.0.0.0 record"
has "$(cat "$file")" "# >>> modules_magisk >>>" "adopt writes the managed section"
eq "$(cat "$file" | grep -c 'foreign-b.example.com')" 1 "adopt does not leave a duplicate line"
eq "$(jget "$(ctl status)" blocked)" "$((before_blocked + 1))" "adopted block is counted in blocked"
eq "$(jget "$(ctl status)" mapped)" "$((before_mapped + 1))" "adopted redirect is counted in mapped"
has "$(ctl exclude-list)" "foreign-a.example.com" "adopt adds the domain to exclusions"
eq "$(ctl adopt)" "adopted=0" "second adopt is a no-op"
# A record that is already managed is consumed, not imported twice.
printf '0.0.0.0 managed.example.com\n' >> "$file"
eq "$(jget "$(ctl status)" foreign)" 1 "a duplicate of a managed host is foreign"
eq "$(ctl adopt)" "adopted=0" "adopt skips an already managed host"
eq "$(jget "$(ctl status)" foreign)" 0 "adopt consumes the duplicate line"
eq "$(cat "$file" | grep -c 'managed.example.com')" 1 "managed host stays single"
ctl remove-domain managed.example.com >/dev/null
# The comment line is not a record and survives adopt; drop it so the later
# "clear all restores base" check compares clean files.
sed -i '/^# 0\.0\.0\.0 commented\.example\.com$/d' "$file"

# --- adopt во время паузы: пишем в снимок, из target строку убираем ---
ctl add block paused-adopt.example.com >/dev/null
ctl pause >/dev/null
printf '10.0.0.3 paused-foreign.example.com\n' >>"$file"
eq "$(jget "$(ctl status)" foreign)" 1 "foreign sees a record added while paused"
eq "$(ctl adopt)" "adopted=1" "adopt while paused imports the record"
has "$(ctl list)" "$(printf 'M\t10.0.0.3\tpaused-foreign.example.com')" "paused adopt is listed from the snapshot"
hasnt "$(cat "$file")" "paused-foreign.example.com" "paused adopt removes the line from the target"
eq "$(jget "$(ctl status)" foreign)" 0 "foreign is zero after a paused adopt"
ctl resume >/dev/null
has "$(cat "$file")" "10.0.0.3 paused-foreign.example.com" "resume writes the adopted record into the section"
eq "$(jget "$(ctl status)" foreign)" 0 "foreign stays zero after resume"

# --- ensure снимает устаревший флаг remove со своего же модуля ---
before_records=$(ctl list | wc -l)
touch "$TMP/data/adb/modules/hosts/remove"
eq "$(ctl ensure)" "$file" "ensure keeps the path when remove is set"
check_ensure=0
[ -f "$TMP/data/adb/modules/hosts/remove" ] && check_ensure=1
eq "$check_ensure" 0 "ensure clears the remove flag on our own module"
eq "$(ctl list | wc -l)" "$before_records" "ensure keeps every record"
eq "$(jget "$(ctl status)" exists)" 1 "status still sees the file after ensure"

# --- однолейбловый хост из adopt можно удалить обратно ---
printf '192.168.1.5 nas\n' >>"$file"
eq "$(jget "$(ctl status)" foreign)" 1 "a single-label record is foreign"
eq "$(ctl adopt)" "adopted=1" "adopt imports a single-label host"
has "$(ctl list)" "$(printf 'M\t192.168.1.5\tnas')" "single-label host is listed"
# A one-label host never becomes an exclusion: a subscription cannot bring it
# back, and such an entry could not be dropped through exclude-remove.
eq "$(ctl exclude-list | grep -cx 'nas')" 0 "adopt does not exclude a one-label host"
eq "$(ctl remove nas)" "ok" "remove accepts a recorded single-label host"
hasnt "$(ctl list)" "$(printf 'M\t192.168.1.5\tnas')" "removed single-label host is gone from the list"
hasnt "$(cat "$file")" "192.168.1.5" "removed single-label host is gone from the file"
# Unknown or malformed names still fail: removal is not a way to add junk.
if ctl remove nosuchhost >/dev/null 2>&1; then bad "remove accepted an unknown host"; else ok; fi
if ctl remove bad_domain >/dev/null 2>&1; then bad "remove accepted an invalid host"; else ok; fi

# --- мусор в исключениях от прошлых версий можно снять ---
printf 'nas\n' >>"$TMP/data/adb/modules_magisk/hosts/exclude"
eq "$(ctl exclude-list | grep -cx 'nas')" 1 "a legacy one-label exclusion is in the file"
eq "$(ctl exclude-remove nas)" "ok" "exclude-remove accepts a stored one-label exclusion"
eq "$(ctl exclude-list | grep -cx 'nas')" 0 "the legacy one-label exclusion is gone"
if ctl exclude-remove absentname >/dev/null 2>&1; then bad "exclude-remove accepted an unknown invalid name"; else ok; fi

# --- очистка ---
ctl clear block >/dev/null
hasnt "$(ctl list)" "$(printf 'B\t')" "clear block removes B"
has "$(ctl list)" "$(printf 'M\t')" "clear block keeps M"
ctl clear all >/dev/null
eq "$(ctl list)" "" "clear all empties list"
eq "$(cat "$file")" "$(cat "$HOSTS_SYS_HOSTS")" "clear all restores base"
hasnt "$(cat "$file")" "# >>> modules_magisk >>>" "markers removed when empty"

# --- remove-domain: удаляет домен из файла целиком (снова через DNS) ---
ctl add block gone.example.com >/dev/null
printf '10.0.0.7 manual.example.com\n' >> "$file"
ctl remove-domain gone.example.com >/dev/null
hasnt "$(ctl list)" "gone.example.com" "remove-domain removes managed"
hasnt "$(cat "$file")" "gone.example.com" "remove-domain removes from file"
ctl remove-domain manual.example.com >/dev/null
hasnt "$(cat "$file")" "manual.example.com" "remove-domain removes unmanaged"
has "$(cat "$file")" "127.0.0.1 localhost" "remove-domain keeps localhost"
printf '10.0.0.8 keep.example.com drop.example.com\n' >> "$file"
ctl remove-domain drop.example.com >/dev/null
has "$(cat "$file")" "10.0.0.8 keep.example.com" "remove-domain keeps other host on line"
hasnt "$(cat "$file")" "drop.example.com" "remove-domain drops target host"
ctl remove-domain keep.example.com >/dev/null
if ctl remove-domain "not a domain" >/dev/null 2>&1; then bad "remove-domain invalid accepted"; else ok; fi
has "$(ctl list-all)" "$(printf '127.0.0.1\tlocalhost')" "list-all shows base entry"
printf '10.0.0.9   spaced.example.com\n' >> "$file"
ctl remove-domain other.example.com >/dev/null
has "$(cat "$file")" '10.0.0.9   spaced.example.com' "remove-domain preserves unrelated whitespace"
ctl remove-domain spaced.example.com >/dev/null

# A one-label host that really is in the file can be removed from it too.
printf '10.0.0.10 nasbox\n' >> "$file"
eq "$(ctl remove-domain nasbox)" "ok" "remove-domain accepts a recorded single-label host"
hasnt "$(cat "$file")" "nasbox" "remove-domain drops the single-label host from the file"
if ctl remove-domain absentname >/dev/null 2>&1; then bad "remove-domain accepted an unknown host"; else ok; fi

# --- raw / path ---
has "$(ctl raw)" "127.0.0.1 localhost" "raw output"
eq "$(ctl path)" "$file" "path output"

# --- disable / enable ---
touch "$TMP/data/adb/modules/hosts/disable"
eq "$(jget "$(ctl status)" disabled)" 1 "disabled detected"
ctl enable >/dev/null
eq "$(jget "$(ctl status)" disabled)" 0 "enable clears flag"
# A module scheduled for removal must be cleared too, or it disappears on reboot.
touch "$TMP/data/adb/modules/hosts/disable" "$TMP/data/adb/modules/hosts/remove"
ctl enable >/dev/null
check_enable=0
[ -f "$TMP/data/adb/modules/hosts/remove" ] && check_enable=1
eq "$check_enable" 0 "enable clears the remove flag"
eq "$(jget "$(ctl status)" disabled)" 0 "enable clears both flags"

# --- apply / live ---
ctl add block live.example.com >/dev/null
eq "$(ctl apply)" "reboot" "apply reports reboot without mount"
cp "$file" "$HOSTS_SYS_HOSTS"
eq "$(jget "$(ctl status)" live)" 1 "live after sync"
eq "$(ctl apply)" "live" "apply reports live when equal"

# A successful bind mount may not reach app namespaces: only "bound" when the
# system file really matches the target.
mkdir -p "$TMP/mountbin"
cat >"$TMP/mountbin/mount" <<'EOF'
#!/bin/sh
[ -n "${HOSTS_TEST_MOUNT_COPY:-}" ] && cp "$3" "$4"
exit 0
EOF
chmod +x "$TMP/mountbin/mount"
ctl add block bound.example.com >/dev/null
eq "$(PATH="$TMP/mountbin:$PATH" HOSTS_NO_MOUNT=0 HOSTS_TEST_MOUNT_COPY=1 ctl apply)" "bound" "apply reports bound when mount is visible"
ctl add block invisible.example.com >/dev/null
eq "$(PATH="$TMP/mountbin:$PATH" HOSTS_NO_MOUNT=0 ctl apply)" "reboot" "apply reports reboot when bind is not visible"

# --- status cache ---
ctl add block cache.example.com >/dev/null
c1=$(ctl status)
c2=$(ctl status)
eq "$c1" "$c2" "repeated status is consistent"
cachefile=$TMP/data/adb/modules_magisk/hosts/live.cache
if [ -f "$cachefile" ]; then ok; else bad "status writes live.cache"; fi
# A sys-hosts edit changes neither the target nor its mtime, so only the cache
# key can notice it.
printf '0.0.0.0 cache.example.com\n' > "$HOSTS_SYS_HOSTS"
eq "$(jget "$(ctl status)" live)" 0 "cache invalidated by sys hosts change"
cp "$file" "$HOSTS_SYS_HOSTS"
eq "$(jget "$(ctl status)" live)" 1 "cache recomputed after sys restore"
ctl status >/dev/null
if [ -f "$cachefile" ]; then ok; else bad "status did not recreate live.cache"; fi
ctl apply >/dev/null
if [ -f "$cachefile" ]; then bad "apply keeps live.cache"; else ok; fi


# --- версия / установка / action ---
VER=$(sed -n 's/^version=//p' "$ROOT/module/module.prop")
eq "$(ctl version)" "$VER" "version command"
eq "$(jget "$(ctl status)" version)" "$VER" "status version"

mkdir -p "$TMP/bin"
{
  printf '#!/bin/sh\n'
  printf 'echo "magisk $*" >> "%s"\n' "$TMP/magisk.log"
  printf 'exit 0\n'
} > "$TMP/bin/magisk"
chmod +x "$TMP/bin/magisk"

zipf=$TMP/fake.zip
printf 'PK\003\004fake' > "$zipf"
out=$(PATH="$TMP/bin:$PATH" ctl install-zip "$zipf")
eq "$out" "ok" "install-zip ok"
has "$(cat "$TMP/magisk.log")" "--install-module $zipf" "install-zip calls magisk"

notzip=$TMP/notzip.bin
printf 'not a zip' > "$notzip"
if PATH="$TMP/bin:$PATH" ctl install-zip "$notzip" >/dev/null 2>&1; then
  bad "non-zip install accepted"
else
  ok
fi

cat > "$TMP/update.json" <<EOF
{"version":"v9.9.9","versionCode":3000000,"zipUrl":"file://$zipf"}
EOF
out=$(PATH="$TMP/bin:$PATH" HOSTS_UPDATE_JSON="file://$TMP/update.json" ctl update-action)
has "$out" "Доступна версия: v9.9.9" "action sees update"
has "$out" "Готово: v9.9.9" "action installs update"
has "$(cat "$TMP/magisk.log")" "--install-module" "action calls installer"

cat > "$TMP/update2.json" <<EOF
{"version":"v2.0.0","versionCode":20000,"zipUrl":"file://$zipf"}
EOF
out=$(PATH="$TMP/bin:$PATH" HOSTS_UPDATE_JSON="file://$TMP/update2.json" ctl update-action)
has "$out" "Обновлений нет" "action up-to-date"

# --- подписки ---
cat > "$TMP/list.txt" <<'EOF'
# test list
0.0.0.0 ads.sub.example
||tracker.sub.example^
plain.sub.example
EOF
out=$(ctl subs-add "file://$TMP/list.txt")
eq "$out" ok "subs-add ok"
has "$(ctl subs-list)" "$(printf 'file://%s\t3\t1' "$TMP/list.txt")" "subs-list count"
st=$(ctl status)
eq "$(jget "$st" subs)" 1 "status subs=1"
# Blank lines in subs.conf must not be counted as subscriptions.
printf '\n\n' >> "$TMP/data/adb/modules_magisk/hosts/subs.conf"
eq "$(jget "$(ctl status)" subs)" 1 "status subs ignores blank lines"
eq "$(jget "$st" subs_domains)" 3 "status subs_domains=3"
has "$(cat "$file")" "0.0.0.0 ads.sub.example" "subs block ads"
has "$(cat "$file")" "0.0.0.0 tracker.sub.example" "subs block tracker"
has "$(cat "$file")" "0.0.0.0 plain.sub.example" "subs block plain"
hasnt "$(ctl list)" "ads.sub.example" "subs not in manual list"

ctl add block ads.sub.example >/dev/null
eq "$(cat "$file" | grep -c 'ads.sub.example')" 1 "manual wins dedupe"

ctl remove-domain plain.sub.example >/dev/null
ctl subs-update >/dev/null
hasnt "$(cat "$file")" "plain.sub.example" "excluded domain not re-added"
eq "$(jget "$(ctl status)" subs_domains)" 1 "subs_domains after exclude"

# --- exclusions: list and remove ---
has "$(ctl exclude-list)" "plain.sub.example" "exclude-list shows the domain"
eq "$(ctl exclude-remove plain.sub.example)" "ok" "exclude-remove ok"
hasnt "$(ctl exclude-list)" "plain.sub.example" "exclude-list drops the domain"
ctl subs-update >/dev/null
has "$(cat "$file")" "0.0.0.0 plain.sub.example" "un-excluded domain returns on update"

# --- subs.conf: comments and a trailing space must not break the cache marker ---
before_domains=$(jget "$(ctl status)" subs_domains)
printf '# комментарий\nfile://%s   \n\n' "$TMP/list.txt" >"$TMP/data/adb/modules_magisk/hosts/subs.conf"
eq "$(jget "$(ctl status)" subs)" 1 "status skips comments in subs.conf"
eq "$(jget "$(ctl status)" subs_domains)" "$before_domains" "a trailing space keeps the cache marker"
eq "$(ctl subs-list)" "$(printf 'file://%s\t3\t1' "$TMP/list.txt")" "subs-list trims the url and skips comments"
ctl subs-update >/dev/null
eq "$(jget "$(ctl status)" subs_domains)" "$before_domains" "subs-update keeps the trimmed url cached"

# --- a repeated subs-add refetches instead of answering "exists" ---
printf '0.0.0.0 reload.sub.example\n' >"$TMP/reload-list.txt"
ctl subs-add "file://$TMP/reload-list.txt" >/dev/null
has "$(cat "$file")" "0.0.0.0 reload.sub.example" "subs-add loads the list"
printf '0.0.0.0 reload.sub.example\n0.0.0.0 reload2.sub.example\n' >"$TMP/reload-list.txt"
eq "$(ctl subs-add "file://$TMP/reload-list.txt")" "ok" "repeated subs-add refetches the url"
has "$(cat "$file")" "0.0.0.0 reload2.sub.example" "repeated subs-add picks up new domains"
ctl subs-remove "file://$TMP/reload-list.txt" >/dev/null
hasnt "$(cat "$file")" "reload2.sub.example" "removed reload subscription is gone"

# --- exclusions match subdomains too ---
cat > "$TMP/tree.txt" <<'EOF'
www.example.com
m.example.com
notexample.com
example.com
EOF
ctl subs-add "file://$TMP/tree.txt" >/dev/null
ctl add block manual.example.com >/dev/null
ctl remove-domain example.com >/dev/null
ctl subs-update >/dev/null
hasnt "$(cat "$file")" "0.0.0.0 www.example.com" "exclude drops www subdomain"
hasnt "$(cat "$file")" "0.0.0.0 m.example.com" "exclude drops m subdomain"
hasnt "$(cat "$file")" "0.0.0.0 example.com" "exclude drops the domain itself"
has "$(cat "$file")" "0.0.0.0 notexample.com" "exclude keeps a similar domain"
has "$(cat "$file")" "0.0.0.0 manual.example.com" "exclude keeps manual records"
ctl subs-remove "file://$TMP/tree.txt" >/dev/null
ctl exclude-remove example.com >/dev/null
ctl remove-domain manual.example.com >/dev/null
if ctl exclude-remove bad_domain >/dev/null 2>&1; then
  bad "exclude-remove accepted an invalid domain"
else
  ok
fi

# --- пауза ---
# The pause flag is raised before the blocks are stripped: if the flag cannot
# be written, the blocks must stay in the file (the UI reads them from there).
ctl add block order.example.com >/dev/null
mkdir "$TMP/data/adb/modules_magisk/hosts/paused"
if ctl pause >/dev/null 2>&1; then bad "pause succeeded without the flag file"; else ok; fi
has "$(cat "$file")" "0.0.0.0 order.example.com" "a failed pause keeps the blocks in the file"
eq "$(jget "$(ctl status)" paused)" 0 "a failed pause leaves no flag"
rmdir "$TMP/data/adb/modules_magisk/hosts/paused"

# A failing strip rolls the flag back: the file still has the blocks, so this
# must not look like a pause. A read-only target cannot be simulated as root.
ctl add block readonly-pause.example.com >/dev/null
if [ "$(id -u)" -eq 0 ]; then
  ok
  ok
else
  chmod 0444 "$file"
  if ctl pause >/dev/null 2>&1; then bad "pause succeeded on a read-only target"; else ok; fi
  chmod 0644 "$file"
  eq "$(jget "$(ctl status)" paused)" 0 "a failed strip rolls the pause flag back"
  has "$(cat "$file")" "0.0.0.0 readonly-pause.example.com" "a failed strip keeps the blocks in place"
fi

ctl add block pause-check.example.com >/dev/null
ctl pause >/dev/null
eq "$(jget "$(ctl status)" paused)" 1 "status paused"
hasnt "$(cat "$file")" "# >>> modules_magisk" "manual block hidden while paused"
hasnt "$(cat "$file")" "# >>> modules_magisk subs" "subs block hidden while paused"
has "$(ctl list)" "pause-check.example.com" "list works while paused"
ctl add block paused.example.com >/dev/null
has "$(ctl list)" "$(printf 'B\t0.0.0.0\tpaused.example.com')" "edit while paused"
hasnt "$(cat "$file")" "paused.example.com" "paused edit not in live file"
ctl resume >/dev/null
eq "$(jget "$(ctl status)" paused)" 0 "status resumed"
has "$(cat "$file")" "paused.example.com" "resume restores paused edit"
has "$(cat "$file")" "0.0.0.0 tracker.sub.example" "resume restores subs"

# --- resume without a pause snapshot must not wipe the blocks in the file ---
ctl add block keep-on-resume.example.com >/dev/null
: > "$TMP/data/adb/modules_magisk/hosts/paused"
rm -f "$TMP/data/adb/modules_magisk/hosts/paused.blocks"
ctl resume >/dev/null
eq "$(jget "$(ctl status)" paused)" 0 "status resumed without snapshot"
has "$(cat "$file")" "0.0.0.0 keep-on-resume.example.com" "resume without snapshot keeps blocks"
ctl remove-domain keep-on-resume.example.com >/dev/null

# --- uninstall: drop both marker sections, keep foreign lines, mark our module ---
ctl add block gone-on-uninstall.example.com >/dev/null
printf '10.0.0.1 foreign.example.com\n' >> "$file"
ctl uninstall >/dev/null
hasnt "$(cat "$file")" "# >>> modules_magisk >>>" "uninstall removes manual markers"
hasnt "$(cat "$file")" "# >>> modules_magisk subs >>>" "uninstall removes subs markers"
hasnt "$(cat "$file")" "gone-on-uninstall.example.com" "uninstall removes managed blocks"
has "$(cat "$file")" "10.0.0.1 foreign.example.com" "uninstall keeps foreign lines"
check_remove=0
[ -f "$TMP/data/adb/modules/hosts/remove" ] && check_remove=1
eq "$check_remove" 1 "uninstall marks our hosts module for removal"

# A foreign hosts provider (different author) is cleaned but never removed.
FOREIGN=$TMP/foreign
mkdir -p "$FOREIGN/modules/hosts/system/etc"
printf 'id=hosts\nname=Other Hosts\nauthor=Someone Else\n' > "$FOREIGN/modules/hosts/module.prop"
printf '127.0.0.1 localhost\n# >>> modules_magisk >>>\n0.0.0.0 foreign-block.example.com\n# <<< modules_magisk <<<\n' > "$FOREIGN/modules/hosts/system/etc/hosts"
HOSTS_ADB_DIR="$FOREIGN" sh "$CTL" uninstall >/dev/null
hasnt "$(cat "$FOREIGN/modules/hosts/system/etc/hosts")" "foreign-block.example.com" "uninstall cleans foreign provider blocks"
check_foreign=0
[ -f "$FOREIGN/modules/hosts/remove" ] && check_foreign=1
eq "$check_foreign" 0 "uninstall does not remove a foreign provider"
has "$(cat "$FOREIGN/modules/hosts/module.prop")" "author=Someone Else" "uninstall keeps foreign module.prop"

# --- target selection: hosts/ first, then by module name, skipping `remove` ---
DET=$TMP/det
mkdir -p "$DET/modules/hosts/system/etc" "$DET/modules/zzz-hosts/system/etc" "$DET/modules/aaa-hosts/system/etc"
printf 'id=zzz-hosts\nauthor=Other\n' >"$DET/modules/zzz-hosts/module.prop"
printf 'id=aaa-hosts\nauthor=Other\n' >"$DET/modules/aaa-hosts/module.prop"
for name in hosts zzz-hosts aaa-hosts; do
  printf '127.0.0.1 localhost\n' >"$DET/modules/$name/system/etc/hosts"
done
# `path` caches its answer, so drop the cache between cases.
detpath() { rm -f "$DET/modules_magisk/hosts/target"; HOSTS_ADB_DIR="$DET" sh "$CTL" path; }
eq "$(detpath)" "$DET/modules/hosts/system/etc/hosts" "target prefers the hosts module"
rm -rf "$DET/modules/hosts"
eq "$(detpath)" "$DET/modules/aaa-hosts/system/etc/hosts" "target falls back to the sorted module name"
touch "$DET/modules/aaa-hosts/remove"
eq "$(detpath)" "$DET/modules/zzz-hosts/system/etc/hosts" "target skips a module marked for removal"
touch "$DET/modules/aaa-hosts/disable"
rm -f "$DET/modules/aaa-hosts/remove"
eq "$(detpath)" "$DET/modules/aaa-hosts/system/etc/hosts" "target keeps a disabled module"
# A cached target whose module is marked for removal is not reused.
mkdir -p "$DET/modules/hosts/system/etc"
printf '127.0.0.1 localhost\n' >"$DET/modules/hosts/system/etc/hosts"
detpath >/dev/null
touch "$DET/modules/hosts/remove"
eq "$(HOSTS_ADB_DIR="$DET" sh "$CTL" path)" "$DET/modules/aaa-hosts/system/etc/hosts" "cached target with remove is skipped"

# --- uninstall while paused just drops the pause snapshot ---
ctl add block paused-uninstall.example.com >/dev/null
ctl pause >/dev/null
hasnt "$(cat "$file")" "# >>> modules_magisk >>>" "paused before uninstall"
ctl uninstall >/dev/null
eq "$(jget "$(ctl status)" paused)" 0 "uninstall clears pause flag"
check_paused=0
[ -f "$TMP/data/adb/modules_magisk/hosts/paused.blocks" ] && check_paused=1
eq "$check_paused" 0 "uninstall drops paused.blocks"

ctl subs-remove "file://$TMP/list.txt" >/dev/null
eq "$(ctl subs-list)" "" "subs-list empty after remove"
hasnt "$(cat "$file")" "0.0.0.0 tracker.sub.example" "subs block removed"
eq "$(jget "$(ctl status)" subs_domains)" 0 "subs_domains zero"

ctl subs-add "file://$TMP/list.txt" >/dev/null
ctl subs-clear >/dev/null
eq "$(ctl subs-list)" "" "subs-list empty after clear"
hasnt "$(cat "$file")" "0.0.0.0 tracker.sub.example" "subs block removed by clear"
eq "$(jget "$(ctl status)" subs_domains)" 0 "subs_domains zero after clear"

# --- subscription fetch failures are reported, not swallowed ---
badurl="file://$TMP/missing-list.txt"
if out=$(ctl subs-add "$badurl" 2>&1); then bad "subs-add accepted a missing file"; else ok; fi
has "$out" "не удалось загрузить" "subs-add failure message"
has "$(ctl subs-list)" "$badurl" "subs-add failure keeps the url"
printf '0.0.0.0 good.sub.example\n' >"$TMP/good-list.txt"
ctl subs-add "file://$TMP/good-list.txt" >/dev/null
out=$(ctl subs-update 2>&1); rc=$?
eq "$rc" 0 "subs-update partial failure exit 0"
has "$out" "updated=1 failed=1" "subs-update partial counts"
ctl subs-remove "file://$TMP/good-list.txt" >/dev/null
out=$(ctl subs-update 2>&1); rc=$?
eq "$rc" 1 "subs-update all failed exit 1"
has "$out" "updated=0 failed=1" "subs-update all failed counts"
ctl subs-clear >/dev/null

# --- lock: a held flock makes a mutating command return busy quickly ---
mkdir -p "$TMP/data/adb/modules_magisk/hosts"
lockfile="$TMP/data/adb/modules_magisk/hosts/hosts.lock"
ready="$TMP/lock.ready"
python3 - "$lockfile" "$ready" <<'PY' &
import fcntl
import sys
import time

handle = open(sys.argv[1], 'a+')
fcntl.flock(handle, fcntl.LOCK_EX)
with open(sys.argv[2], 'w') as marker:
    marker.write('1')
time.sleep(15)
PY
holder=$!
i=0
while [ ! -f "$ready" ] && [ "$i" -lt 50 ]; do
  sleep 0.1
  i=$((i + 1))
done
start=$(date +%s)
out=$(HOSTS_LOCK_TRIES=2 sh "$CTL" add block locked.example.com 2>&1)
rc=$?
elapsed=$(( $(date +%s) - start ))
kill "$holder" 2>/dev/null
wait "$holder" 2>/dev/null
eq "$rc" 3 "lock returns busy exit 3"
has "$out" "busy: another hosts operation is running" "lock returns busy message"
if [ "$elapsed" -lt 4 ]; then ok; else bad "lock took too long: ${elapsed}s"; fi

printf '\n%d passed, %d failed\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
