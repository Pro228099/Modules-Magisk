//! `hostsctl` — systemless hosts editor, subscriptions and updater.

use anyhow::{bail, Result};

use crate::sys;

pub const USAGE: &str = "\
hostsctl — управление systemless hosts

  status                     состояние в JSON
  list                       записи: B|M <TAB> ip <TAB> домен
  add block <домен>          заблокировать (0.0.0.0)
  add block-subs <домен>     блок + частые поддомены (www, m, api…)
  add map <ip> <домен>       перенаправить на ip
  remove <домен>             удалить запись из блока редактора
  remove-domain <домен>      удалить домен из hosts целиком (снова через DNS)
  list-all                   все записи файла (ip<TAB>домен)
  clear block|map|all        очистить список
  import block|map <base64>  массовый импорт (по строке на запись)
  raw                        содержимое файла hosts
  path                       путь к файлу hosts
  ensure                     создать hosts-модуль, если его нет
  enable                     снять флаг disable с hosts-модуля
  apply                      применить сейчас (bind mount), если нужно
  pause                      временно отключить блокировку, сохранив список
  resume                     включить блокировку обратно
  subs-list                  подписки: url<TAB>доменов<TAB>cached
  subs-add <url>             добавить подписку и загрузить
  subs-remove <url>          удалить подписку
  subs-clear                 удалить все подписки
  subs-update                обновить все подписки
  version                    текущая версия модуля
  install-zip <path>         установить модуль из zip
  update-action              проверить и установить обновление (Action)";

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("{USAGE}");
        return Ok(0);
    }
    bail!("mmctl hosts: not implemented yet (stage 2)")
}
