//! `taskctl` — task manager and debloater.

use anyhow::{bail, Result};

use crate::sys;

pub const USAGE: &str = "\
taskctl — task manager

  list                 apps: A|package|pss_kb|procs|user|state|protected|pid|metric
  details <package>    app + process lines
  force-stop <package> am force-stop (protected packages refused)
  kill <pid>           kill -9 a user-app process (protected/system refused)
  open <package>       launch the app
  appinfo <package>    open Android app info
  packages             system packages: P|package|system|disabled|protected
  disable <package>    pm disable-user (protected refused, backed up)
  enable <package>     pm enable
  restore-debloat      re-enable every package in the backup
  autostart            self-start apps: P|package|boot|job|alarm|disabled
  autostart-disable <pkg> block background jobs/alarms + boot receivers
  autostart-disable-full <pkg> fully disable the app (pm disable-user)
  autostart-enable <pkg>  restore the saved appop/components
  icons                icon cache status
  version";

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("{USAGE}");
        return Ok(0);
    }
    bail!("mmctl task: not implemented yet (stage 2)")
}
