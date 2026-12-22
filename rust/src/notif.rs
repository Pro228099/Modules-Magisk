//! Notification scheduler: `notif-ctl`, `notif-scheduler` and
//! `notif-supervisor` share the schedule engine.

use anyhow::{bail, Result};

use crate::sys;

pub const CTL_USAGE: &str = "\
notif-ctl — планировщик уведомлений

  tick                применить расписание сейчас
  status              состояние (key=value)
  restore             вернуть DND/звонок
  enable              включить планировщик
  disable             выключить планировщик
  set-enabled 0|1     переключить планировщик
  log [N]             последние N строк лога
  version             версия модуля";

pub fn run_ctl(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("{CTL_USAGE}");
        return Ok(0);
    }
    bail!("mmctl notif: not implemented yet (stage 2)")
}

pub fn run_scheduler(_args: &[String]) -> Result<i32> {
    bail!("mmctl notif-scheduler: not implemented yet (stage 2)")
}

pub fn run_supervisor(_args: &[String]) -> Result<i32> {
    bail!("mmctl notif-supervisor: not implemented yet (stage 2)")
}
