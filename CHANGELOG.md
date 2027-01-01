## v2.4.25 (2027-01-01)

- fix(hosts): `adopt` больше не записывает в исключения подписок однолейбловые хосты (подписка не может их вернуть), а `exclude-remove` разрешает снять такое исключение, если оно осталось от прошлых версий — мусор в списке исключений больше не накапливается и убирается из UI; для неизвестных невалидных имён прежний отказ

## v2.4.24 (2027-01-01)

- fix(hosts): `remove` и `remove-domain` больше не требуют `valid_domain`, если хост уже есть в файле — однолейбловые записи (например `192.168.1.5 nas`), перенесённые `adopt` из чужих записей, теперь можно удалить из UI. Удаление безопасно, валидация нужна только при добавлении: для несуществующих и невалидных имён прежний отказ сохранён; в исключения подписок такие хосты не попадают
- fix(ui): форма «Удалить из hosts» принимает однолейбловые имена (`nas`), подсказка и плейсхолдер обновлены (RU+EN) — раньше клиентская проверка `validDomain` не давала отправить такое имя
- test(hosts): adopt записи `192.168.1.5 nas` → `remove nas`, `remove-domain` однолейблового хоста из файла, отказ для неизвестных имён; в `test_ui.js` — проверки `validHostName`

## v2.4.23 (2027-01-01)

- fix(hosts): `adopt` больше не теряет записи при сбое — порядок стал `write_entries` → strip → `subs_rebuild`, target перечитывается после записи, а `strip_hosts_from_text` не трогает строки внутри секций модуля (маркеры и комментарии сохраняются). При сбое на любом шаге записи либо уже в управляемой секции, либо остались foreign: баннер покажется снова и повторный `adopt` дочистит
- fix(hosts): модуль с флагом `remove` пропускается при выборе target и в кэше, и в `modules/hosts`; `ensure` снимает `remove` со своего модуля, чтобы пересозданный hosts не удалился при следующей загрузке вместе с записями
- fix(hosts): если `pause` не смог вырезать блоки из файла, флаг паузы откатывается и ошибка пробрасывается — состояние остаётся «не пауза», блоки на месте
- fix(hosts): стандартные `ip6-localnet`, `ip6-mcastprefix`, `ip6-allnodes`, `ip6-allrouters` не считаются чужими записями (их адрес не проверяется)
- test(hosts): `adopt` во время паузы, `ensure` с флагом `remove`, откат `pause` на файле только для чтения, кэшированный target с `remove`, strip не трогает секции модуля

## v2.4.22 (2027-01-01)

- feat(hosts): команда `adopt` и поле `foreign` в `status` — записи вне маркеров (старый hosts-модуль, AdAway, ручная правка) больше не теряются: WebUI показывает баннер «В файле есть N записей вне управления модуля» с кнопкой «Импортировать», импорт переносит их в управляемую секцию (0.0.0.0/:: → блокировка, остальные IP → перенаправление), дедуплицирует по домену и добавляет домены в исключения
- fix(ui): чип Hosts на главном экране учитывает перенаправления (`mapped`), а не только блокировки и подписки — «0 доменов» при одних редиректах больше не показывается
- fix(hosts): `subs-list`/`status`/`subs-update`/`subs-rebuild` одинаково разбирают `subs.conf` (trim, пропуск комментариев), поэтому URL с пробельным хвостом больше не даёт «доменов: 0»; `subs-remove` тоже сравнивает с trim
- fix(ui): подписка с неудачной загрузкой помечается «не загружена» и получает кнопку «Повторить», а повторный `subs-add` того же URL снова скачивает список вместо ответа `exists`
- fix(hosts): `pause` ставит флаг паузы до вырезки блоков — сбой на полпути больше не прячет записи из UI
- fix(hosts): выбор target детерминирован (сначала `modules/hosts`, затем кандидаты по имени, модули с флагом `remove` пропускаются)
- fix(ui): при занятости `run()`/`runSubs()` возвращают признак пропуска, поэтому поля ввода очищаются только после реального успеха
- fix(hosts): `import map` принимает несколько доменов после IP, как `import block`
- fix(hosts): `subs_extract_domains` распознаёт IP строго (`valid_ip`), из-за чего домены вида `dead.beef` больше не теряются
- fix(hosts): `enable` снимает и флаг `remove`, а не только `disable`
- fix(ui): массовый импорт суммирует `added`/`skipped` ответов бэкенда и показывает реальные числа
- fix(post-fs-data): `MODDIR` определяется через case-паттерн, как в `service.sh`/`action.sh`

## v2.4.21 (2026-12-30)

- feat(notif): add a with-sound restore mode

## v2.4.20 (2026-12-30)

- feat(debloat): package knowledge base and batch disabling
- feat(hosts): file import, subtree exclusions and a status cache
- feat(ui): live status chips on the home cards
- feat(notif): sleep until the next schedule transition
- refactor(locks): use flock for notifications and zram locks

## v2.4.19 (2026-12-28)

- docs(changelog): record the review fixes under Unreleased
- docs: fix task cache lifetime and document remove exclusions/BT persist
- fix(ui): use vm.* as the empty vm_fail_key fallback
- feat(action): show Tasks status in the Action button output
- fix(zram): keep LMKD_AUTO_START when restoring lmkd
- fix(bt): restart Bluetooth on restore when properties changed
- fix(ci): widen versionCode formula to avoid collisions
- fix(zram): restart lmkd on restore only when something changed
- fix(hosts): import every host from multi-host block lines
- fix(hosts): report subscription fetch failures instead of ok
- fix(locks): break locks left over from a previous boot
- fix(tasks): parse Android u<user>_a<app> uid names correctly
- fix(tasks): back up autostart full-disable in debloat.bak
- fix(zram): roll back to the saved state when apply fails after swapoff
- fix(zram): apply a priority-only change instead of reporting ok
- feat(uninstall): restore hosts and debloat on module removal
- fix(uninstall): re-enable globbing after sourcing notif-lib.sh

## v2.4.18 (2026-12-24)

- feat(notif): manual restore target selection

## v2.4.17 (2026-12-24)

- feat(notif): ручной выбор состояния восстановления — после расписания и при выключении модуля DND и звонок можно вернуть не только «как было», но и в вибрацию, беззвучно, приоритетные или полную тишину
- build(deps): bump actions/upload-artifact from 4 to 7

## v2.4.16 (2026-12-24)

- feat(zram): тумблер «Применять при загрузке» (AUTO_START) удалён — при включённом управлении настройки применяются при загрузке автоматически, при выключенном загрузочный прогон ничего не трогает; старые конфиги с AUTO_START не ломаются
- feat(hosts): команды `exclude-list`/`exclude-remove` и список исключений в разделе «Файл» с кнопкой «Снять»; массовый импорт режется на чанки и больше не упирается в лимит аргумента shell
- fix(ui): второй confirm закрывает первый; таймауты деблоата/hosts/уведомлений увеличены; кэш задач v3; rawExec не падает от запоздавшего колбэка; confirm-модалка закрывается по Escape с focus-trap
- fix(hosts): «bound» печатается только если `/system/etc/hosts` реально совпал с target, иначе «reboot»; установщик модуля получил таймаут 120 с
- fix(backend): `write_in_place` делает fsync файла, `write_atomic` — fsync родительского каталога; `command_timeout` не висит, если внук держит pipe
- feat(installer): guard Android 8+ (API 26) до создания каталогов
- fix(notif): демон не запускается без правил; сохранение первого правила сразу включает планировщик
- chore: dependabot для cargo/github-actions, service.sh уважает `MODULES_MAGISK_DATA_DIR`, runtime-кэш иконок не попадает в zip, README про Action и zram

## v2.4.15 (2026-12-24)

- fix(notif): лок без pid-файла больше не остаётся навсегда — после бюджета последовательных попыток он один раз снимается (как в `nss_acquire_lock`); живой holder по-прежнему ждёт до `tries`, мёртвый pid ломается сразу
- fix(zram): то же для `zram.lock` — зависший после падения между `mkdir` и записью pid лок больше не блокирует подсистему до перезагрузки

## v2.4.14 (2026-12-24)

- fix(tasks): критические пакеты защищены и в «Автозапуске» — бейдж «защищено», без кнопок «Отключить»/«Выключить»; фантомные uid из jobs/alarms отброшены
- fix(notif): uninstall.sh останавливает supervisor; повторное включение не плодит второй демон; легаси-режимы «Звук»/«Только будильники» показываются как «Не менять»/«Приоритетные»
- fix(bt): AUTO_START=false больше не применяет свойства при загрузке; кнопки WebUI ждут до 60 с; «Заблокировано» считается по обоим свойствам
- fix(zram): выключение swap переживает перезагрузку; «Сбросить к системному» восстанавливает устройство из сохранённого состояния
- fix(hosts): импорт «Блокировка» принимает строки «ip домен»; resume без снимка не стирает блоки; счётчик подписок без пустых строк; IPv4 с ведущими нулями отклоняется
- fix(ui): деблоат с таймаутом 30 с; правило «весь день» заканчивается в ближайшую полночь; в RU-словаре задач убран дубль ключа
- fix(backend): mkdir-локи ждут pid-файл вместо мгновенного захвата; иконки запускаются через setsid, зависшие `*.tmp` чистятся

## v2.4.13 (2026-12-22)

- Rust backend (mmctl) + review fixes (#2)

## Unreleased

- feat(notif): режим восстановления «Со звуком» — после расписания DND выключается, звонок возвращается в обычный режим со звуком
- feat(debloat): база знаний по 148 пакетам (ru/en название и описание, риск safe/caution/danger, привязка к производителю), фильтры «рекомендованные»/по риску/«для моего устройства», чекбоксы и батч-отключение выбранных с прогрессом и предупреждением о danger
- feat(hosts): импорт `.txt` (до 5 МБ и 50 000 строк), исключения подписок матчат домен и все поддомены, `status` кэширует подсчёт в `hosts/live.cache` (сброс при `apply`)
- feat(ui): живые чипы на домашних карточках (hosts/notifications/zram/bluetooth, кэш задач) с обновлением не чаще раза в 30 с
- feat(notif): демон спит до ближайшей границы расписания (кап 15 минут) вместо минутных тиков, просыпается по SIGUSR1 от `notif-ctl`; `status` показывает `next_change_min`/`next_at`/`next_kind`
- feat(locks): notif и zram сериализуются flock-файлами `notifications/lock.flock` и `zram/zram.flock`; старые mkdir-каталоги удаляются при первом захвате (после обновления нужна перезагрузка)
- fix(uninstall): `set +f` после `notif-lib.sh` — очистка данных снова работает; удаление модуля снимает hosts-блоки и возвращает отключённые приложения (`hostsctl uninstall`, `taskctl restore-all`)
- fix(zram): смена `PRIORITY` применяется (swapoff + swapon -p), неудачный apply откатывается к сохранённому состоянию, `lmkd-restore` не перезапускает lmkd без файла и не трогает `LMKD_AUTO_START`
- fix(tasks): «Восстановить все» покрывает выключение из «Автозапуска»; uid `u0_a123`/`u0_i5` разбираются верно
- fix(locks): boot_id в локе icon-boot — лок с прошлой загрузки больше не висит из-за переиспользованного pid; icon-boot ждёт pid и пишет маркер только после успеха
- fix(hosts): подписки сообщают об ошибках загрузки (`updated=N failed=M`), импорт берёт все хосты из строки
- fix(bt): `restore` перезапускает Bluetooth, если свойства изменились и BT включён
- fix(ci): versionCode = MAJOR*1000000+MINOR*10000+PATCH, текущий код 2040018
- feat(action): статус Tasks в Action
- docs: кэш задач — час; `remove` добавляет исключение подписки; persist AVRCP переживает ребут
- feat(backend): модуль только arm64 (aarch64), установщик отсекает 32-битные устройства
- fix(hosts): non-blocking FileLock с retry ~5s и busy/exit 3 (hosts и bt)
- fix(hosts): JSON unescape для update.json
- fix(backend): fsync атомарных записей и kill process group на таймауте
- fix(hosts): сериализация изменений, лимит и таймауты подписок, экранирование JSON, атомарные кэши
- fix(notif): демон отвязывается через setsid, state/baseline пишутся атомарно
- fix(config): при дубле ключа побеждает последнее значение
- fix(ui): числовой `paused` из hosts status больше не отскакивает
- fix(zram): `ALGO=auto` не затирается fallback-алгоритмом, честный лог перезапуска LMKD
- feat(backend): единый Rust-бинарь `mmctl` вместо shell-логики; WebUI, пути данных и форматы вывода без изменений

## v2.4.12 (2026-12-22)

- feat(hosts): delete all subscriptions and expose the list

## v2.4.11 (2026-12-22)

- docs: add the bot card and AI instructions for keeping it fresh

## v2.4.10 (2026-12-22)

- fix(notifications): read the real ringer mode from AudioService

## v2.4.9 (2026-12-21)

- feat(notifications): simplify mode presets

## v2.4.8 (2026-12-21)

- fix(notifications): stop ringer/DND oscillation

## v2.4.7 (2026-12-21)

- fix(notifications): restore ringer after DND ends

## v2.4.6 (2026-12-21)

- feat(zram): add 100% RAM size preset

## v2.4.5 (2026-12-20)

- fix(zram): accept manual VM keys from the WebUI

## v2.4.4 (2026-12-20)

- fix(notifications): ringer/DND switch, legacy rules and disable errors

## v2.4.3 (2026-12-19)

- ci: make actionlint find the workflow and avoid ls in run scripts
- feat(zram): device selector, vendor autodetect, lock and LMKD preset fill

## v2.4.2 (2026-12-19)

- fix(zram): show enabled hint when applied is true

## v2.4.1 (2026-12-19)

- fix(zram): avoid 32-bit shell overflow for sizes above 4 GiB

## v2.4.0 (2026-12-19)

- feat(zram): add Xiaomi vendor swap-service control

## v2.3.5 (2026-12-19)

- fix(zram): autofill empty LMKD presets and detect vendor swap service

## v2.3.4 (2026-12-19)

- fix(zram): tolerate small size rounding when checking applied

## v2.3.3 (2026-12-19)

- fix(zram): verify actual disksize and report LMKD fail key

## v2.3.2 (2026-12-19)

- feat(zram): show LMKD preset values and reduce false not-applied

## v2.3.1 (2026-12-19)

- fix(zram): explain why applied=0 in the UI and status

## v2.3.0 (2026-12-19)

- feat(lmkd): add gentle LMKD relaxation presets to Zram

## v2.2.1 (2026-12-19)

- fix(zram): restore negative system swap priority

## v2.2.0 (2026-12-19)

- feat(zram): add zram swap tool with WebUI, tests and boot apply

## v2.1.16 (2026-12-19)

- fix(tasks): strip UID from deviceidle allowlist package names

## v2.1.15 (2026-12-19)

- fix(tasks): drop unsupported deviceidle whitelist -s

## v2.1.14 (2026-12-19)

- fix(tasks): remove system allowlist entries on autostart disable

## v2.1.13 (2026-12-18)

- feat(tasks): persistent/allowlist autostart and full app disable

## v2.1.12 (2026-12-15)

- perf(tasks): open app details from the preloaded process list

## v2.1.11 (2026-12-15)

- feat: simplify task filters and add ready-made hosts blocklists

## v2.1.10 (2026-12-15)

- fix(ui): use an in-page confirm modal; verify appops on autostart disable

## v2.1.9 (2026-12-15)

- feat(tasks): actually disable autostart instead of hiding

## v2.1.8 (2026-12-15)

- fix(icons): compile with public types, reflect hidden AssetManager/Resources

## v2.1.7 (2026-12-15)

- fix(icons): public AssetManager/Resources, no hidden API; autostart hide

## v2.1.6 (2026-12-15)

- fix(tasks): detach icon helper, log it, and widen autostart sources

## v2.1.5 (2026-12-15)

- fix: pass the compiled AppIcons class to d8

## v2.1.4 (2026-12-15)

- fix: build appicons.dex without the hidden ActivityThread import

## v2.1.3 (2026-12-15)

- feat(tasks): real icons, autostart tab, faster scan

## v2.1.2 (2026-12-15)

- feat: hosts subscriptions/pause, debloat, diagnostics, home screen

## v2.1.1 (2026-12-11)

- feat(tasks): copy the whole app/memory list

## v2.1.0 (2026-12-11)

- feat: replace Private DNS with a task manager

## v2.0.9 (2026-12-10)

- fix(notifications): keep a separate baseline across state loss

## v2.0.8 (2026-12-10)

- chore: harden and optimize all subsystems

## v2.0.7 (2026-12-10)

- feat(notifications): one Android mode per rule instead of DND+ringer

## v2.0.6 (2026-12-10)

- fix(notifications): let DND own the ringer to stop the feedback loop

## v2.0.5 (2026-12-10)

- fix(notifications): stop DND flapping and add diagnostics

## v2.0.4 (2026-12-10)

- feat: Bluetooth tab to block AVRCP media control

## v2.0.3 (2026-12-09)

- feat(hosts): remove a domain from the hosts file

## v2.0.2 (2026-12-09)

- test: derive hosts version from module.prop
- feat: master switches for notifications and private DNS; dynamic footer

## v2.0.1 (2026-12-09)

- fix(webui): init panels after deferred scripts register

# Changelog

## v2.0.0 (2026-12-09)

Первый выпуск объединённого модуля. Три прежних модуля собраны в один
устанавливаемый модуль с единым WebUI для KsuWebUI (RU + EN) и общим
автообновлением через Magisk.

- **Hosts** — редактор systemless hosts: блокировка домена (`0.0.0.0`),
  перенаправление на любой IPv4/IPv6, массовый импорт, добавление частых
  поддоменов, просмотр и копирование файла hosts.
- **Уведомления** — расписание «Не беспокоить» и беззвучного звонка по дням
  недели и времени, интервалы через полночь, объединение пересекающихся правил,
  восстановление прежнего режима.
- **Private DNS** — авто-отключение Private DNS на время VPN с восстановлением
  прежней настройки; событийный watcher, интерфейсный сторож и страховочный
  опрос; настройки и лог прямо в WebUI.

Новые пути (чистая установка):

- данные модуля: `/data/adb/modules_magisk/`
- hosts: `/data/adb/modules_magisk/hosts/`
- уведомления: `/data/adb/modules_magisk/notifications/`
- Private DNS: `/data/adb/modules_magisk/dns/` (`dns.conf`, `dns.log`, `state`)

Старые отдельные модули (`hosts_magisk`, `notifications_scheduler`,
`private_dns_auto_toggle`) нужно удалить — они больше не обновляются.
