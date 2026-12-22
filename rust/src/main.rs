//! `mmctl` — single multicall binary for the Modules Magisk module.
//!
//! It is invoked either through a symlink named after a legacy tool
//! (`hostsctl`, `taskctl`, `zramctl`, `btctl`, `diagctl`, `notif-ctl`,
//! `notif-scheduler`, `notif-supervisor`) or as `mmctl <tool> ...`.

#![allow(dead_code)] // TODO(stage 2): drop once every module uses the shared helpers.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod bt;
mod config;
mod diag;
mod hosts;
mod notif;
mod sys;
mod task;
mod zram;

use std::path::Path;
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Hosts,
    Task,
    Zram,
    Bt,
    Diag,
    NotifCtl,
    NotifScheduler,
    NotifSupervisor,
}

fn tool_from_name(name: &str) -> Option<Tool> {
    let name = name.strip_suffix(".sh").unwrap_or(name);
    match name {
        "hostsctl" => Some(Tool::Hosts),
        "taskctl" => Some(Tool::Task),
        "zramctl" => Some(Tool::Zram),
        "btctl" => Some(Tool::Bt),
        "diagctl" => Some(Tool::Diag),
        "notif-ctl" => Some(Tool::NotifCtl),
        "notif-scheduler" => Some(Tool::NotifScheduler),
        "notif-supervisor" => Some(Tool::NotifSupervisor),
        _ => None,
    }
}

fn tool_from_subcommand(name: &str) -> Option<Tool> {
    match name {
        "hosts" => Some(Tool::Hosts),
        "task" => Some(Tool::Task),
        "zram" => Some(Tool::Zram),
        "bt" => Some(Tool::Bt),
        "diag" => Some(Tool::Diag),
        "notif" => Some(Tool::NotifCtl),
        "notif-scheduler" => Some(Tool::NotifScheduler),
        "notif-supervisor" => Some(Tool::NotifSupervisor),
        _ => None,
    }
}

fn main() -> ExitCode {
    let mut raw = std::env::args_os().map(|arg| arg.to_string_lossy().into_owned());
    let argv0 = raw.next().unwrap_or_default();
    let rest: Vec<String> = raw.collect();

    let base = Path::new(&argv0)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    let (tool, args) = match tool_from_name(&base) {
        Some(tool) => (tool, rest),
        None => {
            if rest.is_empty() {
                print_help();
                return ExitCode::SUCCESS;
            }
            match rest[0].as_str() {
                "-h" | "--help" | "help" => {
                    print_help();
                    return ExitCode::SUCCESS;
                }
                "-V" | "--version" | "version" => {
                    print_version();
                    return ExitCode::SUCCESS;
                }
                sub => match tool_from_subcommand(sub) {
                    Some(tool) => (tool, rest[1..].to_vec()),
                    None => {
                        eprintln!("mmctl: unknown command: {sub}");
                        eprintln!();
                        print_help_to_stderr();
                        return ExitCode::from(2);
                    }
                },
            }
        }
    };

    let result = match tool {
        Tool::Hosts => hosts::run(&args),
        Tool::Task => task::run(&args),
        Tool::Zram => zram::run(&args),
        Tool::Bt => bt::run(&args),
        Tool::Diag => diag::run(&args),
        Tool::NotifCtl => notif::run_ctl(&args),
        Tool::NotifScheduler => notif::run_scheduler(&args),
        Tool::NotifSupervisor => notif::run_supervisor(&args),
    };

    match result {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(err) => {
            eprintln!("{err:#}");
            ExitCode::from(1)
        }
    }
}

fn print_version() {
    println!("mmctl {}", env!("CARGO_PKG_VERSION"));
}

fn print_help() {
    println!("{HELP}");
}

fn print_help_to_stderr() {
    eprintln!("{HELP}");
}

const HELP: &str = "\
mmctl — multicall backend for the Modules Magisk module

Usage:
  mmctl <tool> <command> [args]
  hostsctl <command> [args]        (symlink)
  taskctl <command> [args]
  zramctl <command> [args]
  btctl <command> [args]
  diagctl
  notif-ctl <command> [args]
  notif-scheduler                  (daemon loop)
  notif-supervisor                 (daemon supervisor)

Tools:
  hosts      systemless hosts editor, subscriptions and updater
  task       task manager and debloater
  zram       zram swap tuner and LMKD presets
  bt         Bluetooth AVRCP media-control blocker
  diag       one-shot diagnostics bundle
  notif      DND/ringer schedule and the notification daemon

  -h, --help       show this help
  -V, --version    show the binary version
";
