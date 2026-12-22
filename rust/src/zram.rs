//! `zramctl` — zram swap tuner and LMKD presets.

use anyhow::{bail, Result};

use crate::sys;

pub const USAGE: &str = "\
zramctl — swap в сжатой памяти (zram)

  status              состояние (key=value)
  enable              включить и применить настройки
  disable             выключить swap и освободить zram
  apply [--boot]      применить конфиг (--boot для загрузки)
  set KEY VALUE       изменить настройку без применения
  preset NAME         economy|balanced|aggressive|full|system
  restore             вернуть системные настройки zram
  uninstall           выключить swap перед удалением модуля
  lmkd-preset NAME    light|balanced|aggressive|custom
  lmkd-apply [--boot] применить LMKD (--boot для post-fs-data)
  lmkd-restore        вернуть системные LMKD
  vendor-stop         остановить vendor swap-service
  vendor-start        запустить vendor swap-service обратно
  vendor-apply        остановить vendor service при загрузке (если включено)
  log [N]             последние N строк лога
  version             версия модуля";

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("{USAGE}");
        return Ok(0);
    }
    bail!("mmctl zram: not implemented yet (stage 2)")
}
