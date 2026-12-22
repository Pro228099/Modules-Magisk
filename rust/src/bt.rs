//! `btctl` — Bluetooth AVRCP media-control blocker.
//!
//! Stage 2 will port the shell implementation; the CLI surface is fixed here.

use anyhow::{bail, Result};

use crate::sys;

pub const USAGE: &str = "\
btctl — блокировка медиа-управления Bluetooth (AVRCP Target)

  status              состояние (key=value)
  enable              включить блокировку и перезапустить Bluetooth
  disable             выключить блокировку и перезапустить Bluetooth
  apply [--no-restart] применить конфиг (--no-restart для загрузки)
  restart             перезапустить Bluetooth
  set KEY VALUE       ENABLED/AUTO_START = true|false
  log [N]             последние N строк лога
  restore             вернуть медиа-управление (для удаления)";

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("{USAGE}");
        return Ok(0);
    }
    bail!("mmctl bt: not implemented yet (stage 2)")
}
