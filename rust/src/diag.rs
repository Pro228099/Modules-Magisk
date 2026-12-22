//! `diagctl` — one-shot diagnostics bundle for support.

use anyhow::{bail, Result};

use crate::sys;

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("diagctl — one-shot diagnostics bundle for support");
        return Ok(0);
    }
    bail!("mmctl diag: not implemented yet (stage 2)")
}
