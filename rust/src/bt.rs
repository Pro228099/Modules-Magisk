//! `btctl` — Bluetooth AVRCP media-control blocker.
//!
//! Disables AVRCP Target so headphones/headsets cannot pause, play or skip
//! tracks. Control from the phone keeps working.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use anyhow::Result;

use crate::config::Config;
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

const PROP_AVRCP: &str = "bluetooth.profile.avrcp.target.enabled";
const PROP_NEWAVRCP: &str = "persist.bluetooth.enablenewavrcp";
const RESETPROP_FALLBACKS: &[&str] = &[
    "/data/adb/magisk/resetprop",
    "/data/adb/ksu/bin/resetprop",
    "/data/adb/ap/bin/resetprop",
];

struct Env {
    data_dir: PathBuf,
    conf: PathBuf,
    log: PathBuf,
    svc: String,
    cmd: String,
    getprop: String,
    settings: String,
    setprop: String,
    resetprop: Option<String>,
}

impl Env {
    fn new() -> Self {
        let data_dir = sys::env_path("BT_DATA_DIR", format!("{}/bluetooth", sys::DATA_ROOT));
        let conf = sys::env_path("BT_CONF", data_dir.join("bt.conf"));
        let log = sys::env_path("BT_LOG", data_dir.join("bt.log"));
        Self {
            data_dir,
            conf,
            log,
            svc: sys::env_string("BT_SVC_BIN", "svc"),
            cmd: sys::env_string("BT_CMD_BIN", "cmd"),
            getprop: sys::env_string("BT_GETPROP_BIN", "getprop"),
            settings: sys::env_string("BT_SETTINGS_BIN", "settings"),
            setprop: sys::env_string("BT_SETPROP_BIN", "setprop"),
            resetprop: find_resetprop(),
        }
    }
}

fn find_resetprop() -> Option<String> {
    if let Some(value) = std::env::var_os("BT_RESETPROP_BIN") {
        if !value.is_empty() {
            let path = PathBuf::from(value);
            if sys::is_executable(&path) {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    if sys::command_exists("resetprop") {
        return Some("resetprop".to_string());
    }
    RESETPROP_FALLBACKS
        .iter()
        .find(|candidate| sys::is_executable(&PathBuf::from(candidate)))
        .map(|candidate| (*candidate).to_string())
}

#[derive(Clone, Copy)]
struct Settings {
    enabled: bool,
    auto_start: bool,
}

fn load(env: &Env) -> Settings {
    let config = Config::load(&env.conf);
    Settings {
        enabled: config.get_bool("ENABLED", false),
        auto_start: config.get_bool("AUTO_START", true),
    }
}

fn save_key(env: &Env, key: &str, value: &str) -> Result<()> {
    let _ = sys::ensure_dir(&env.data_dir);
    if !env.conf.exists() {
        sys::write_atomic(
            &env.conf,
            b"# Modules Magisk bluetooth\nENABLED=false\nAUTO_START=true\n",
        )?;
    }
    let mut config = Config::load(&env.conf);
    config.set(key, value);
    config.save()?;
    sys::set_mode(&env.conf, 0o600);
    Ok(())
}

fn log(env: &Env, message: &str) {
    sys::log_line(&env.log, message);
}

fn run_capture(program: &str, args: &[&str]) -> String {
    match sys::command_timeout(program, args, Duration::from_secs(10)) {
        Some(output) => {
            let text = String::from_utf8_lossy(&output.stdout);
            text.replace('\r', "").trim_end_matches('\n').to_string()
        }
        None => String::new(),
    }
}

fn getprop(env: &Env, key: &str) -> String {
    run_capture(&env.getprop, &[key])
}

fn bt_state(env: &Env) -> &'static str {
    match run_capture(&env.settings, &["get", "global", "bluetooth_on"]).as_str() {
        "1" => "on",
        "0" => "off",
        _ => "unknown",
    }
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    matches!(
        sys::command_timeout(program, args, Duration::from_secs(10)),
        Some(output) if output.status.success()
    )
}

fn setprop(env: &Env, key: &str, value: &str, allow_setprop: bool) -> bool {
    if let Some(resetprop) = &env.resetprop {
        if succeeds(resetprop, &["-n", key, value]) {
            return true;
        }
    }
    allow_setprop && succeeds(&env.setprop, &[key, value])
}

fn restart(env: &Env) {
    if sys::env_string("BT_SKIP_RESTART", "0") == "1" {
        return;
    }
    if !succeeds(&env.svc, &["bluetooth", "disable"]) {
        let _ = succeeds(&env.cmd, &["bluetooth_manager", "disable"]);
    }
    let delay = sys::env_string("BT_RESTART_DELAY", "2")
        .parse::<u64>()
        .unwrap_or(2);
    thread::sleep(Duration::from_secs(delay));
    if !succeeds(&env.svc, &["bluetooth", "enable"]) {
        let _ = succeeds(&env.cmd, &["bluetooth_manager", "enable"]);
    }
    thread::sleep(Duration::from_secs(1));
    log(env, "Bluetooth restarted");
}

fn apply_props(env: &Env, enabled: bool, allow_setprop: bool) {
    let value = if enabled { "false" } else { "true" };
    let _ = setprop(env, PROP_AVRCP, value, allow_setprop);
    let _ = setprop(env, PROP_NEWAVRCP, value, allow_setprop);
    if enabled {
        log(env, "AVRCP target disabled (headset media control blocked)");
    } else {
        log(env, "AVRCP target enabled (headset media control allowed)");
    }
}

fn status(env: &Env) {
    let settings = load(env);
    let cur = getprop(env, PROP_AVRCP);
    let new = getprop(env, PROP_NEWAVRCP);
    let applied = if settings.enabled {
        cur == "false" && new == "false"
    } else {
        cur != "false" && new != "false"
    };
    let resetprop = env.resetprop.clone().unwrap_or_else(|| "none".to_string());

    println!("enabled={}", settings.enabled);
    println!("auto_start={}", settings.auto_start);
    println!("prop={PROP_AVRCP}");
    println!("prop_value={cur}");
    println!("new_prop_value={new}");
    println!("applied={}", u8::from(applied));
    println!("resetprop={resetprop}");
    println!("bt_state={}", bt_state(env));
    println!("version={}", sys::module_version());
}

fn enable(env: &Env) -> Result<i32> {
    let cur = getprop(env, PROP_AVRCP);
    let new = getprop(env, PROP_NEWAVRCP);
    save_key(env, "ENABLED", "true")?;
    apply_props(env, true, true);
    if cur != "false" || new != "false" {
        restart(env);
    }
    println!("ok");
    Ok(0)
}

fn disable(env: &Env) -> Result<i32> {
    let cur = getprop(env, PROP_AVRCP);
    let new = getprop(env, PROP_NEWAVRCP);
    save_key(env, "ENABLED", "false")?;
    apply_props(env, false, true);
    if cur == "false" || new == "false" {
        restart(env);
    }
    println!("ok");
    Ok(0)
}

fn apply(env: &Env, mode: &str) -> Result<i32> {
    let allow_setprop = mode != "--no-restart";
    let settings = load(env);
    if mode == "--no-restart" && !settings.auto_start {
        log(env, "auto_start off, skip");
        println!("ok");
        return Ok(0);
    }
    if settings.enabled {
        apply_props(env, true, allow_setprop);
    } else if mode != "--no-restart" {
        // At boot with the feature off, leave whatever the ROM configured.
        apply_props(env, false, allow_setprop);
    }
    if mode != "--no-restart" {
        restart(env);
    }
    println!("ok");
    Ok(0)
}

fn set(env: &Env, key: &str, value: &str) -> Result<i32> {
    match key {
        "ENABLED" | "AUTO_START" => {
            if !matches!(value, "true" | "false") {
                eprintln!("bad value for {key}");
                return Ok(2);
            }
        }
        _ => {
            eprintln!("unknown key: {key}");
            return Ok(2);
        }
    }
    save_key(env, key, value)?;
    println!("ok");
    Ok(0)
}

fn print_log(env: &Env, count: &str) -> Result<i32> {
    let count = count.parse::<usize>().unwrap_or(200);
    print!("{}", sys::tail_lines(&env.log, count));
    Ok(0)
}

pub fn run(args: &[String]) -> Result<i32> {
    let env = Env::new();
    let command = args.first().map(String::as_str).unwrap_or("status");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    let mutating = matches!(
        command,
        "enable" | "disable" | "apply" | "restart" | "set" | "restore"
    );
    let _lock = if mutating {
        let tries = sys::env_string("BT_LOCK_TRIES", "25")
            .parse::<u32>()
            .unwrap_or(25);
        match sys::FileLock::acquire(&env.data_dir.join("bt.lock"), tries) {
            Ok(lock) => Some(lock),
            Err(_) => {
                eprintln!("busy: another bt operation is running");
                return Ok(3);
            }
        }
    } else {
        None
    };

    match command {
        "status" => {
            status(&env);
            Ok(0)
        }
        "enable" => enable(&env),
        "disable" => disable(&env),
        "apply" => apply(&env, rest.first().map(String::as_str).unwrap_or("")),
        "restart" => {
            restart(&env);
            println!("ok");
            Ok(0)
        }
        "set" => set(
            &env,
            rest.first().map(String::as_str).unwrap_or(""),
            rest.get(1).map(String::as_str).unwrap_or(""),
        ),
        "log" => print_log(&env, rest.first().map(String::as_str).unwrap_or("200")),
        "restore" => {
            let cur = getprop(&env, PROP_AVRCP);
            let new = getprop(&env, PROP_NEWAVRCP);
            apply_props(&env, false, true);
            let changed = getprop(&env, PROP_AVRCP) != cur || getprop(&env, PROP_NEWAVRCP) != new;
            // A running stack keeps AVRCP locked until the next reboot.
            if changed && bt_state(&env) == "on" {
                restart(&env);
            }
            println!("ok");
            Ok(0)
        }
        "version" => {
            println!("{}", sys::module_version());
            Ok(0)
        }
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(0)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(2)
        }
    }
}
