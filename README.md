# Modules Magisk

Четыре инструмента в одном: **Hosts**, **Уведомления**, **Private DNS** и **Bluetooth**.
Один устанавливаемый модуль, один общий WebUI для **KsuWebUI** на русском и
английском, одно автообновление через Magisk.

Подходит для **Magisk**, **KernelSU** и **APatch**. Минимальная версия Android —
9 (API 28), потому что это максимум из требований трёх прежних модулей.

## Четыре вкладки

### 1. Hosts — редактор systemless hosts

Лёгкий редактор файла `hosts` с живым применением.

- **Блокировка** — домен уходит на `0.0.0.0`.
- **Перенаправление** — домен → любой IPv4/IPv6 (локальный сервер, NAS и т.п.).
- **Списки** — обе вкладки показывают текущие записи, их можно удалять.
- **Массовый импорт** — вставка списка строками (`домен` или `ip домен`).
- **Поддомены** — галочка добавляет частые поддомены (`www`, `m`, `api`…).
- **Файл** — просмотр и копирование текущего `hosts`, а также удаление домена
  из файла целиком (включая записи вне маркеров). После удаления домен снова
  разрешается через DNS.
- Записи хранятся между маркерами `# >>> modules_magisk >>>`, всё вне маркеров
  не трогается. Запись идёт на месте (inode сохраняется), поэтому bind-mount
  Magisk видит изменения без перезагрузки.

### 2. Уведомления — тихий режим по расписанию

Планировщик «Не беспокоить» и беззвучного звонка по времени и дням недели.

- Несколько независимых правил: свои дни, время начала и конца.
- Интервалы через полночь (например, 23:00–07:00).
- Для каждого правила отдельно: режим DND (не менять / приоритетные / полная
  тишина / только будильники) и звонок (не менять / беззвучно / вибрация).
- Пересекающиеся правила объединяются: выбирается более строгий режим.
- «Восстанавливать прежний режим» — вернуть DND и звонок, которые были до
  начала расписания.
- **Главный выключатель «Модуль включён»** — полностью отключает планировщик
  (демон останавливается, DND/звонок возвращаются в прежнее состояние).
- **Не трогает лишнее**: если правило не меняет DND (или звонок), модуль его не
  перезаписывает — ручные изменения DND, которые правило не контролирует,
  остаются в силе. Это убирает «дёрганье» DND, когда правило управляет только
  звонком (или наоборот).
- Вкладка предупреждает, если установлен старый отдельный модуль
  `notifications_scheduler`, и показывает лог — по нему видно, кто меняет DND.
- Проверка раз в минуту; демон переживает перезагрузку.

### 3. Private DNS — авто-отключение при VPN

Выключает «Приватный DNS» на время работы VPN и возвращает прежнюю настройку
после отключения — чтобы DNS-запросы не уходили мимо VPN.

- **Событийный watcher** слушает `logcat -s Vpn`.
- **Интерфейсный сторож** замечает `tun*`/`ppp*`/`wg*`/… за ~1 секунду даже при
  молчащем логе.
- **Страховочный опрос** ловит VPN без видимого интерфейса.
- Сохраняет и восстанавливает именно вашу настройку (`off`/`opportunistic`/
  `hostname` и адрес сервера).
- **Главный выключатель «Модуль включён»** — останавливает демон и возвращает
  прежнюю настройку Private DNS.
- В WebUI: статус (VPN, режим, демон, удерживается ли DNS), переключатели
  «запускать при загрузке», «реагировать на события», «писать лог», «возвращать
  DNS при удалении», выбор режима при VPN, кнопки «Проверить сейчас» и
  «Перезапустить демон», просмотр лога.

### 4. Bluetooth — блокировка медиа-сигналов наушников

Отключает **AVRCP Target**: Bluetooth-устройства (наушники, гарнитуры, авто)
больше не могут управлять воспроизведением — ставить паузу, включать,
переключать треки. Управление с телефона работает как обычно.

- Работает через системные свойства
  `bluetooth.profile.avrcp.target.enabled=false` и
  `persist.bluetooth.enablenewavrcp=false` (через `resetprop`).
- **Главный выключатель** — включает/выключает блокировку; при переключении
  Bluetooth перезапускается, чтобы применить свойство.
- **«Применять при загрузке»** — свойство выставляется в `post-fs-data` до
  старта Bluetooth, поэтому после перезагрузки ничего делать не нужно.
- В WebUI: статус (Bluetooth вкл/выкл, AVRCP заблокирован/разрешён, применено
  ли), кнопки «Применить сейчас» и «Перезапустить Bluetooth», лог.

Важно: AVRCP Target отключается **для всех** Bluetooth-устройств, а не только
для одних наушников — это ограничение самого Android-свойства. Если наушники
шлют кнопки не по AVRCP, а как HID-клавиатуру, это свойство их не остановит.

## Установка

1. Скачайте `Modules-Magisk-*.zip` из [релизов](https://github.com/Pro228099/Modules-Magisk/releases).
2. Установите zip в Magisk / KernelSU / APatch.
3. **Удалите старые отдельные модули** `Hosts-Magisk`, `Notifications-magisk`,
   `Private_DNS_Auto_toggle-magisk`, если они установлены: иначе будут работать
   два демона сразу. Установщик выведет предупреждение, если найдёт их.
4. Перезагрузите устройство.
5. Откройте модуль в **KsuWebUI** — там четыре вкладки. Внизу показывается
   фактическая версия установленного модуля (читается из `module.prop`).

## Обновление

В `module.prop` указан `updateJson`, поэтому менеджер сам показывает кнопку
обновления, когда в репозитории появляется новый `update.json` и релиз.
CI на каждый пуш в `main` поднимает patch-версию, собирает zip, создаёт тег и
релиз и обновляет `update.json`.

Кнопка **Action** (⚡) в менеджере показывает статус всех трёх подсистем,
применяет расписание уведомлений и разово проверяет/перезапускает DNS-демон.

## Пути данных

Всё лежит в новом каталоге `/data/adb/modules_magisk/`:

| Что | Путь |
|-----|------|
| hosts (кэш/временные файлы) | `/data/adb/modules_magisk/hosts/` |
| уведомления (config, state, log, lock) | `/data/adb/modules_magisk/notifications/` |
| Private DNS (config, log, state, pid) | `/data/adb/modules_magisk/dns/` |
| Bluetooth (config, log) | `/data/adb/modules_magisk/bluetooth/` |

Сам systemless hosts, как и раньше, живёт в отдельном модуле
`/data/adb/modules/hosts/system/etc/hosts` (его создаёт `hostsctl`).

## Сборка и тесты

```sh
sh tests/test_hostsctl.sh     # логика hostsctl на временном дереве
sh tests/test_notif.sh        # логика планировщика уведомлений
sh tests/test_dns.sh          # сценарии Private DNS (sh)
sh tests/test_bt.sh           # блокировка AVRCP
SHELL_BIN=mksh sh tests/test_dns.sh
node --check module/webroot/*.js
node tests/test_ui.js         # чистые функции WebUI
shellcheck -s sh module/bin/* module/*.sh tests/*.sh scripts/build.sh
sh scripts/build.sh           # dist/Modules-Magisk-<version>.zip
```

CI (`.github/workflows/build.yml`) гоняет всё это на каждый push/PR, а при push
в `main` собирает zip, создаёт тег и релиз и обновляет `update.json`.

## Структура

```
module/
  module.prop          метаданные модуля
  customize.sh         установщик: права, каталоги, systemless hosts
  post-fs-data.sh      восстановление systemless hosts
  service.sh           запуск планировщика, DNS-демона, применение BT
  action.sh            статус + разовое применение
  uninstall.sh         остановка демонов, возврат DNS/DND/AVRCP, очистка
  bin/hostsctl         логика Hosts (POSIX sh)
  bin/notif-lib.sh     библиотека планировщика уведомлений
  bin/notif-ctl.sh     CLI уведомлений (tick/status/restore/version)
  bin/notif-scheduler.sh  минутный цикл планировщика
  bin/dns-common.sh    логика Private DNS (watcher/supervisor)
  bin/dnsctl           CLI Private DNS для WebUI
  bin/btctl            CLI блокировки Bluetooth (AVRCP)
  dns.conf             шаблон конфига Private DNS
  bt.conf              шаблон конфига Bluetooth
  webroot/             единый WebUI: index.html, style.css,
                       app.js (мост/вкладки/i18n), hosts.js,
                       notifications.js, dns.js, bt.js
tests/                 shell- и JS-тесты
scripts/build.sh       сборка zip
update.json            апдейтер Magisk
```

## Ограничения

- `hosts` влияет только на разрешение имён; приложения со своим DoH/DoT или
  обращением по IP это не обойдёт. Настоящий `*.домен` требует локального
  DNS-прокси — это другой модуль.
- Смена DND/звонка из shell ограничена на некоторых OEM-прошивках; модуль
  пробует несколько способов и пишет ошибку в лог.
- Private DNS и встроенное расписание DND Android могут переопределять друг
  друга — не включайте оба одновременно.
- Если DND «дёргается» туда-обратно, почти всегда есть второй контроллер:
  встроенное расписание Android, старый модуль `notifications_scheduler` или
  ручное переключение. Модуль пишет в лог `changed externally`, когда видит
  внешнее изменение DND/звонка.
- Bluetooth-блокировка отключает AVRCP Target глобально (для всех
  BT-устройств) и не перехватывает HID-кнопки, если наушники шлют их как
  клавиатуру.

## Лицензия

MIT — см. [LICENSE](LICENSE).

---

**English.** One Magisk module that bundles four tools with a single KsuWebUI
(RU/EN): a systemless **hosts** editor (block/redirect domains), a silent-mode /
Do Not Disturb **scheduler** by weekday and time, a **Private DNS** auto toggle
that turns Private DNS off while a VPN is active and restores it after, and a
**Bluetooth** media-control blocker (disables AVRCP Target so headphones cannot
pause or skip tracks).
Works on Magisk, KernelSU and APatch; Android 9+ (API 28). Auto-updates through
`updateJson`. Data lives under `/data/adb/modules_magisk/`. Remove the old
separate modules before installing this one.
