//! `diagctl` — one-shot diagnostics bundle for support.

use std::time::Duration;

use anyhow::Result;

use crate::sys;

fn run_tool(args: &[&str]) -> String {
    let Ok(exe) = std::env::current_exe() else {
        return String::new();
    };
    let program = exe.to_string_lossy().into_owned();
    match sys::command_timeout(&program, args, Duration::from_secs(30)) {
        Some(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            text.trim_end().to_string()
        }
        None => String::new(),
    }
}

fn prop(key: &str) -> String {
    sys::command_timeout("getprop", &[key], Duration::from_secs(10))
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn run(args: &[String]) -> Result<i32> {
    if sys::wants_help(args) {
        println!("diagctl — one-shot diagnostics bundle for support");
        return Ok(0);
    }
    let version = sys::module_version();
    let release = prop("ro.build.version.release");
    let sdk = prop("ro.build.version.sdk");
    let model = prop("ro.product.model");
    let device = prop("ro.product.device");
    let kernel = sys::command_timeout("uname", &["-r"], Duration::from_secs(10))
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();

    println!("Modules Magisk diagnostics");
    println!(
        "version={}",
        if version.is_empty() { "?" } else { &version }
    );
    println!("android={release} ({sdk})");
    println!("device={model} ({device})");
    println!("kernel={kernel}");
    println!();
    println!("--- hosts ---");
    println!("{}", run_tool(&["hosts", "status"]));
    println!();
    println!("--- notifications ---");
    println!("{}", run_tool(&["notif", "status"]));
    println!();
    println!("--- bluetooth ---");
    println!("{}", run_tool(&["bt", "status"]));
    println!();
    println!("--- zram ---");
    println!("{}", run_tool(&["zram", "status"]));
    println!();
    println!("--- tasks ---");
    println!("{}", run_tool(&["task", "version"]));
    println!();
    println!("--- notification log (last 80) ---");
    println!("{}", run_tool(&["notif", "log", "80"]));
    println!();
    println!("--- bluetooth log (last 80) ---");
    println!("{}", run_tool(&["bt", "log", "80"]));
    println!();
    println!("--- zram log (last 80) ---");
    println!("{}", run_tool(&["zram", "log", "80"]));
    Ok(0)
}
