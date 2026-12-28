//! `zramctl` — zram swap tuner and LMKD presets.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Result;

use crate::config::Config;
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

const RESETPROP_FALLBACKS: &[&str] = &[
    "/data/adb/magisk/resetprop",
    "/data/adb/ksu/bin/resetprop",
    "/data/adb/ap/bin/resetprop",
];
const VM_KEYS: [&str; 5] = [
    "swappiness",
    "page_cluster",
    "vfs_cache_pressure",
    "watermark_boost_factor",
    "watermark_scale_factor",
];
const LMKD_KEYS: [&str; 12] = [
    "LMKD_USE_PSI",
    "LMKD_SWAP_FREE_LOW",
    "LMKD_PSI_PARTIAL_MS",
    "LMKD_PSI_COMPLETE_MS",
    "LMKD_THR_MIN",
    "LMKD_THR_MAX",
    "LMKD_CRITICAL_UPGRADE",
    "LMKD_UPGRADE_PRESSURE",
    "LMKD_DOWNGRADE_PRESSURE",
    "LMKD_KILL_HEAVIEST",
    "LMKD_KILL_TIMEOUT_MS",
    "LMKD_USE_MINFREE",
];
const KNOWN_SET_KEYS: &[&str] = &[
    "ENABLED",
    "CONFIGURED",
    "DEVICE",
    "SIZE_PERCENT",
    "SIZE_MB",
    "ALGO",
    "PRIORITY",
    "MEM_LIMIT_MB",
    "SWAPPINESS",
    "PAGE_CLUSTER",
    "VFS_CACHE_PRESSURE",
    "WATERMARK_BOOST_FACTOR",
    "WATERMARK_SCALE_FACTOR",
    "LMKD_ENABLED",
    "LMKD_PRESET",
    "LMKD_AUTO_START",
    "LMKD_USE_PSI",
    "LMKD_SWAP_FREE_LOW",
    "LMKD_PSI_PARTIAL_MS",
    "LMKD_PSI_COMPLETE_MS",
    "LMKD_THR_MIN",
    "LMKD_THR_MAX",
    "LMKD_CRITICAL_UPGRADE",
    "LMKD_UPGRADE_PRESSURE",
    "LMKD_DOWNGRADE_PRESSURE",
    "LMKD_KILL_HEAVIEST",
    "LMKD_KILL_TIMEOUT_MS",
    "LMKD_USE_MINFREE",
    "STOP_VENDOR_SWAP",
    "VENDOR_SWAP_SERVICE",
];
const DEFAULTS: &str = "\
# Modules Magisk — zram
ENABLED=false
CONFIGURED=false
DEVICE=zram0
SIZE_PERCENT=50
SIZE_MB=0
ALGO=auto
PRIORITY=100
MEM_LIMIT_MB=0
SWAPPINESS=100
PAGE_CLUSTER=0
VFS_CACHE_PRESSURE=
WATERMARK_BOOST_FACTOR=
WATERMARK_SCALE_FACTOR=
LMKD_ENABLED=false
LMKD_PRESET=light
LMKD_AUTO_START=true
LMKD_USE_PSI=
LMKD_SWAP_FREE_LOW=
LMKD_PSI_PARTIAL_MS=
LMKD_PSI_COMPLETE_MS=
LMKD_THR_MIN=
LMKD_THR_MAX=
LMKD_CRITICAL_UPGRADE=
LMKD_UPGRADE_PRESSURE=
LMKD_DOWNGRADE_PRESSURE=
LMKD_KILL_HEAVIEST=
LMKD_KILL_TIMEOUT_MS=
LMKD_USE_MINFREE=
STOP_VENDOR_SWAP=false
VENDOR_SWAP_SERVICE=auto
";

struct Env {
    data_dir: PathBuf,
    conf: PathBuf,
    log: PathBuf,
    orig: PathBuf,
    orig_vm: PathBuf,
    lmkd_orig: PathBuf,
    lmkd_restart_flag: PathBuf,
    sys_block: PathBuf,
    swaps_file: PathBuf,
    meminfo_file: PathBuf,
    vm_dir: PathBuf,
    dev_block: PathBuf,
    dev_plain: PathBuf,
    mkswap: String,
    swapon: String,
    swapoff: String,
    reset_bin: Option<String>,
    getprop: String,
    setprop: String,
    stop_bin: String,
    start_bin: String,
    resetprop: Option<String>,
}

impl Env {
    fn new() -> Self {
        let data_dir = sys::env_path("ZRAM_DATA_DIR", format!("{}/zram", sys::DATA_ROOT));
        let reset_bin = sys::env_string("ZRAM_RESET_BIN", "");
        Self {
            data_dir: data_dir.clone(),
            conf: sys::env_path("ZRAM_CONF", data_dir.join("zram.conf")),
            log: sys::env_path("ZRAM_LOG", data_dir.join("zram.log")),
            orig: data_dir.join("original"),
            orig_vm: data_dir.join("original.vm"),
            lmkd_orig: data_dir.join("lmkd.original"),
            lmkd_restart_flag: data_dir.join("lmkd.restart"),
            sys_block: sys::env_path("ZRAM_SYS_BLOCK", "/sys/block"),
            swaps_file: sys::env_path("ZRAM_SWAPS_FILE", "/proc/swaps"),
            meminfo_file: sys::env_path("ZRAM_MEMINFO_FILE", "/proc/meminfo"),
            vm_dir: sys::env_path("ZRAM_VM_DIR", "/proc/sys/vm"),
            dev_block: sys::env_path("ZRAM_DEV_BLOCK", "/dev/block"),
            dev_plain: sys::env_path("ZRAM_DEV_PLAIN", "/dev"),
            mkswap: sys::env_string("ZRAM_MKSWAP_BIN", "mkswap"),
            swapon: sys::env_string("ZRAM_SWAPON_BIN", "swapon"),
            swapoff: sys::env_string("ZRAM_SWAPOFF_BIN", "swapoff"),
            reset_bin: if reset_bin.is_empty() {
                None
            } else {
                Some(reset_bin)
            },
            getprop: sys::env_string("ZRAM_GETPROP_BIN", "getprop"),
            setprop: sys::env_string("ZRAM_SETPROP_BIN", "setprop"),
            stop_bin: sys::env_string("ZRAM_STOP_BIN", "stop"),
            start_bin: sys::env_string("ZRAM_START_BIN", "start"),
            resetprop: find_resetprop("ZRAM_RESETPROP_BIN"),
        }
    }
}

fn find_resetprop(var: &str) -> Option<String> {
    if let Some(value) = std::env::var_os(var) {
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

#[derive(Clone)]
struct Settings {
    enabled: bool,
    configured: bool,
    device: String,
    size_percent: u64,
    size_mb: u64,
    algo: String,
    priority: u64,
    mem_limit_mb: u64,
    swappiness: String,
    page_cluster: String,
    vfs_cache_pressure: String,
    watermark_boost_factor: String,
    watermark_scale_factor: String,
    lmkd_enabled: bool,
    lmkd_preset: String,
    lmkd_auto_start: bool,
    lmkd_use_psi: String,
    lmkd_swap_free_low: String,
    lmkd_psi_partial_ms: String,
    lmkd_psi_complete_ms: String,
    lmkd_thr_min: String,
    lmkd_thr_max: String,
    lmkd_critical_upgrade: String,
    lmkd_upgrade_pressure: String,
    lmkd_downgrade_pressure: String,
    lmkd_kill_heaviest: String,
    lmkd_kill_timeout_ms: String,
    lmkd_use_minfree: String,
    stop_vendor_swap: bool,
    vendor_swap_service: String,
}

impl Settings {
    fn defaults() -> Self {
        Self {
            enabled: false,
            configured: false,
            device: "zram0".to_string(),
            size_percent: 50,
            size_mb: 0,
            algo: "auto".to_string(),
            priority: 100,
            mem_limit_mb: 0,
            swappiness: "100".to_string(),
            page_cluster: "0".to_string(),
            vfs_cache_pressure: String::new(),
            watermark_boost_factor: String::new(),
            watermark_scale_factor: String::new(),
            lmkd_enabled: false,
            lmkd_preset: "light".to_string(),
            lmkd_auto_start: true,
            lmkd_use_psi: String::new(),
            lmkd_swap_free_low: String::new(),
            lmkd_psi_partial_ms: String::new(),
            lmkd_psi_complete_ms: String::new(),
            lmkd_thr_min: String::new(),
            lmkd_thr_max: String::new(),
            lmkd_critical_upgrade: String::new(),
            lmkd_upgrade_pressure: String::new(),
            lmkd_downgrade_pressure: String::new(),
            lmkd_kill_heaviest: String::new(),
            lmkd_kill_timeout_ms: String::new(),
            lmkd_use_minfree: String::new(),
            stop_vendor_swap: false,
            vendor_swap_service: "auto".to_string(),
        }
    }

    fn lmkd_value(&self, key: &str) -> &str {
        match key {
            "LMKD_USE_PSI" => &self.lmkd_use_psi,
            "LMKD_SWAP_FREE_LOW" => &self.lmkd_swap_free_low,
            "LMKD_PSI_PARTIAL_MS" => &self.lmkd_psi_partial_ms,
            "LMKD_PSI_COMPLETE_MS" => &self.lmkd_psi_complete_ms,
            "LMKD_THR_MIN" => &self.lmkd_thr_min,
            "LMKD_THR_MAX" => &self.lmkd_thr_max,
            "LMKD_CRITICAL_UPGRADE" => &self.lmkd_critical_upgrade,
            "LMKD_UPGRADE_PRESSURE" => &self.lmkd_upgrade_pressure,
            "LMKD_DOWNGRADE_PRESSURE" => &self.lmkd_downgrade_pressure,
            "LMKD_KILL_HEAVIEST" => &self.lmkd_kill_heaviest,
            "LMKD_KILL_TIMEOUT_MS" => &self.lmkd_kill_timeout_ms,
            "LMKD_USE_MINFREE" => &self.lmkd_use_minfree,
            _ => "",
        }
    }
}

fn lmkd_prop(key: &str) -> &'static str {
    match key {
        "LMKD_USE_PSI" => "ro.lmk.use_psi",
        "LMKD_SWAP_FREE_LOW" => "ro.lmk.swap_free_low_percentage",
        "LMKD_PSI_PARTIAL_MS" => "ro.lmk.psi_partial_stall_ms",
        "LMKD_PSI_COMPLETE_MS" => "ro.lmk.psi_complete_stall_ms",
        "LMKD_THR_MIN" => "ro.lmk.thr_min",
        "LMKD_THR_MAX" => "ro.lmk.thr_max",
        "LMKD_CRITICAL_UPGRADE" => "ro.lmk.critical_upgrade",
        "LMKD_UPGRADE_PRESSURE" => "ro.lmk.upgrade_pressure",
        "LMKD_DOWNGRADE_PRESSURE" => "ro.lmk.downgrade_pressure",
        "LMKD_KILL_HEAVIEST" => "ro.lmk.kill_heaviest_task",
        "LMKD_KILL_TIMEOUT_MS" => "ro.lmk.kill_timeout_ms",
        "LMKD_USE_MINFREE" => "ro.lmk.use_minfree_levels",
        _ => "",
    }
}

fn parse_digits(value: &str) -> Option<u64> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok()
}

fn digits_bounded(value: &str, max: u64) -> Option<u64> {
    parse_digits(value).filter(|n| *n <= max)
}

fn valid_device(value: &str) -> bool {
    value == "auto"
        || value
            .strip_prefix("zram")
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn valid_algo(value: &str) -> bool {
    if value == "auto" {
        return true;
    }
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        }
        _ => false,
    }
}

fn valid_vendor_service(value: &str) -> bool {
    value == "auto"
        || (!value.is_empty()
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
}

fn bounded_string(config: &Config, key: &str, default: &str, max: u64) -> String {
    match config.get(key) {
        Some("") => String::new(),
        Some(value) => digits_bounded(value, max)
            .map(|_| value.to_string())
            .unwrap_or_else(|| default.to_string()),
        None => default.to_string(),
    }
}

fn tri_string(config: &Config, key: &str) -> String {
    match config.get(key) {
        Some("") => String::new(),
        Some(value @ ("true" | "false")) => value.to_string(),
        _ => String::new(),
    }
}

fn bool_value(config: &Config, key: &str, default: bool) -> bool {
    match config.get(key) {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

fn load(env: &Env) -> Settings {
    let config = Config::load(&env.conf);
    let mut settings = Settings::defaults();

    settings.enabled = bool_value(&config, "ENABLED", false);
    settings.configured = bool_value(&config, "CONFIGURED", false);
    if let Some(value) = config.get("DEVICE") {
        if valid_device(value) {
            settings.device = value.to_string();
        }
    }
    if let Some(value) = config
        .get("SIZE_PERCENT")
        .and_then(|v| digits_bounded(v, 100))
    {
        settings.size_percent = value;
    }
    if let Some(value) = config
        .get("SIZE_MB")
        .and_then(|v| digits_bounded(v, 2_097_152))
    {
        settings.size_mb = value;
    }
    if let Some(value) = config.get("ALGO") {
        if valid_algo(value) {
            settings.algo = value.to_string();
        }
    }
    if let Some(value) = config
        .get("PRIORITY")
        .and_then(|v| digits_bounded(v, 32_767))
    {
        settings.priority = value;
    }
    if let Some(value) = config
        .get("MEM_LIMIT_MB")
        .and_then(|v| digits_bounded(v, 2_097_152))
    {
        settings.mem_limit_mb = value;
    }
    settings.swappiness = bounded_string(&config, "SWAPPINESS", "100", 200);
    settings.page_cluster = bounded_string(&config, "PAGE_CLUSTER", "0", 6);
    settings.vfs_cache_pressure = bounded_string(&config, "VFS_CACHE_PRESSURE", "", 1000);
    settings.watermark_boost_factor =
        bounded_string(&config, "WATERMARK_BOOST_FACTOR", "", 1_000_000);
    settings.watermark_scale_factor =
        bounded_string(&config, "WATERMARK_SCALE_FACTOR", "", 1_000_000);

    settings.lmkd_enabled = bool_value(&config, "LMKD_ENABLED", false);
    settings.lmkd_auto_start = bool_value(&config, "LMKD_AUTO_START", true);
    if let Some(value) = config.get("LMKD_PRESET") {
        if matches!(value, "light" | "balanced" | "aggressive" | "custom") {
            settings.lmkd_preset = value.to_string();
        }
    }
    settings.lmkd_use_psi = tri_string(&config, "LMKD_USE_PSI");
    settings.lmkd_swap_free_low = bounded_string(&config, "LMKD_SWAP_FREE_LOW", "", 100);
    settings.lmkd_psi_partial_ms = bounded_string(&config, "LMKD_PSI_PARTIAL_MS", "", 10_000);
    settings.lmkd_psi_complete_ms = bounded_string(&config, "LMKD_PSI_COMPLETE_MS", "", 10_000);
    settings.lmkd_thr_min = bounded_string(&config, "LMKD_THR_MIN", "", 100);
    settings.lmkd_thr_max = bounded_string(&config, "LMKD_THR_MAX", "", 100);
    settings.lmkd_critical_upgrade = tri_string(&config, "LMKD_CRITICAL_UPGRADE");
    settings.lmkd_upgrade_pressure = bounded_string(&config, "LMKD_UPGRADE_PRESSURE", "", 100);
    settings.lmkd_downgrade_pressure = bounded_string(&config, "LMKD_DOWNGRADE_PRESSURE", "", 100);
    settings.lmkd_kill_heaviest = tri_string(&config, "LMKD_KILL_HEAVIEST");
    settings.lmkd_kill_timeout_ms = bounded_string(&config, "LMKD_KILL_TIMEOUT_MS", "", 10_000);
    settings.lmkd_use_minfree = tri_string(&config, "LMKD_USE_MINFREE");

    settings.stop_vendor_swap = bool_value(&config, "STOP_VENDOR_SWAP", false);
    if let Some(value) = config.get("VENDOR_SWAP_SERVICE") {
        if valid_vendor_service(value) {
            settings.vendor_swap_service = value.to_string();
        }
    }
    settings
}

fn write_defaults(env: &Env) -> Result<()> {
    sys::write_atomic(&env.conf, DEFAULTS.as_bytes())?;
    sys::set_mode(&env.conf, 0o600);
    Ok(())
}

fn save_key(env: &Env, key: &str, value: &str) -> Result<()> {
    let _ = sys::ensure_dir(&env.data_dir);
    if !env.conf.exists() {
        write_defaults(env)?;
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

struct LockDir {
    path: PathBuf,
    pid: u32,
}

impl LockDir {
    fn acquire(env: &Env) -> Option<Self> {
        let _ = sys::ensure_dir(&env.data_dir);
        let path = env.data_dir.join("zram.lock");
        let tries = sys::env_string("ZRAM_LOCK_TRIES", "50")
            .parse::<u32>()
            .unwrap_or(50)
            .max(1);
        // `attempt` bounds the wait for a live holder; `pidless` counts
        // consecutive retries where the pid file was absent or unreadable.
        let mut attempt = 0;
        let mut pidless = 0;
        let mut broke = false;
        let mut broke_boot = false;
        loop {
            if fs::create_dir(&path).is_ok() {
                let pid = std::process::id();
                let _ = fs::write(path.join("pid"), format!("{pid}\n"));
                let boot = sys::boot_id();
                if !boot.is_empty() {
                    let _ = fs::write(path.join("boot_id"), format!("{boot}\n"));
                }
                return Some(Self { path, pid });
            }
            let current_boot = sys::boot_id();
            let saved_boot = sys::read_trim(&path.join("boot_id")).unwrap_or_default();
            if !current_boot.is_empty() && !saved_boot.is_empty() && saved_boot != current_boot {
                // The holder was created before the last reboot; its pid may
                // now belong to an unrelated live process.
                if broke_boot {
                    return None;
                }
                broke_boot = true;
                let _ = fs::remove_dir_all(&path);
                pidless = 0;
                attempt = 0;
                continue;
            }
            let holder =
                sys::read_trim(&path.join("pid")).and_then(|value| value.parse::<i32>().ok());
            match holder {
                Some(pid) if pid > 0 && process_alive(pid) => {
                    // A live holder showed up: the pid-less streak is over.
                    pidless = 0;
                }
                Some(_) => {
                    // The holder is gone: break a stale lock immediately.
                    let _ = fs::remove_dir_all(&path);
                    pidless = 0;
                }
                None => {
                    pidless += 1;
                    if pidless >= tries {
                        if broke {
                            // The stale lock could not be replaced; report
                            // busy instead of spinning forever.
                            return None;
                        }
                        broke = true;
                        // The holder died between mkdir and writing its pid,
                        // so the lock would stay forever (even across
                        // reboots). Break it once; the next iteration creates
                        // it.
                        let _ = fs::remove_dir_all(&path);
                        pidless = 0;
                        attempt = 0;
                        continue;
                    }
                }
            }
            attempt += 1;
            if attempt >= tries {
                return None;
            }
            thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for LockDir {
    fn drop(&mut self) {
        let holder = sys::read_trim(&self.path.join("pid"));
        if holder
            .as_deref()
            .map_or(true, |pid| pid == self.pid.to_string())
        {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn process_alive(pid: i32) -> bool {
    // SAFETY: kill(pid, 0) only checks for existence/permission.
    unsafe { libc::kill(pid, 0) == 0 }
}

struct Device {
    dev: String,
    sys: PathBuf,
    node: PathBuf,
    supported: bool,
}

fn is_zram_name(name: &str) -> bool {
    name.strip_prefix("zram")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn find_device(env: &Env, settings: &Settings) -> String {
    if settings.device != "auto" {
        return settings.device.clone();
    }
    if env.sys_block.join("zram0/disksize").exists() {
        return "zram0".to_string();
    }
    if let Some(text) = sys::read_to_string(&env.swaps_file) {
        for line in text.lines().skip(1) {
            if let Some(first) = line.split_whitespace().next() {
                let name = Path::new(first)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if is_zram_name(&name) {
                    return name;
                }
            }
        }
    }
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&env.sys_block) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("zram") {
                names.push(name);
            }
        }
    }
    names.sort();
    names
        .into_iter()
        .next()
        .unwrap_or_else(|| "zram0".to_string())
}

fn device_by_name(env: &Env, dev: &str) -> Device {
    let sys = env.sys_block.join(dev);
    let node = if env.dev_block.join(dev).exists() {
        env.dev_block.join(dev)
    } else if env.dev_plain.join(dev).exists() {
        env.dev_plain.join(dev)
    } else {
        env.dev_block.join(dev)
    };
    let supported = sys.is_dir() && sys.join("disksize").exists();
    Device {
        dev: dev.to_string(),
        sys,
        node,
        supported,
    }
}

fn resolve(env: &Env, settings: &Settings) -> Device {
    device_by_name(env, &find_device(env, settings))
}

fn read_name(device: &Device, name: &str) -> String {
    sys::read_trim(&device.sys.join(name)).unwrap_or_default()
}

fn disksize_bytes(device: &Device) -> u64 {
    parse_digits(&read_name(device, "disksize")).unwrap_or(0)
}

fn mem_limit_bytes(device: &Device) -> u64 {
    parse_digits(&read_name(device, "mem_limit")).unwrap_or(0)
}

fn mem_total_kb(env: &Env) -> u64 {
    let Some(text) = sys::read_to_string(&env.meminfo_file) else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Some(value) = rest.split_whitespace().next() {
                return parse_digits(value).unwrap_or(0);
            }
        }
    }
    0
}

fn bytes_to_mb(bytes: u64) -> u64 {
    (bytes + 524_288) / 1_048_576
}

fn mb_to_bytes(mb: u64) -> u64 {
    mb.saturating_mul(1_048_576)
}

fn bytes_close(left: u64, right: u64) -> bool {
    left.abs_diff(right) < 4096
}

fn size_close(left: u64, right: u64) -> bool {
    left.abs_diff(right) <= (right / 100).max(64)
}

fn available_algos(raw: &str) -> String {
    raw.split_whitespace()
        .map(|token| token.trim_start_matches('[').trim_end_matches(']'))
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn current_algo(raw: &str) -> String {
    for token in raw.split_whitespace() {
        if token.starts_with('[') && token.ends_with(']') && token.len() >= 2 {
            return token[1..token.len() - 1].to_string();
        }
    }
    raw.split_whitespace().next().unwrap_or("").to_string()
}

fn target_algo(settings: &Settings, available: &str) -> String {
    let tokens: Vec<&str> = available.split_whitespace().collect();
    if settings.algo != "auto" && tokens.contains(&settings.algo.as_str()) {
        return settings.algo.clone();
    }
    for candidate in ["zstd", "lz4", "lzo-rle", "lzo", "deflate"] {
        if tokens.contains(&candidate) {
            return candidate.to_string();
        }
    }
    tokens
        .first()
        .map(|token| (*token).to_string())
        .unwrap_or_default()
}

fn target_mb(settings: &Settings, mem_total: u64, cur_bytes: u64) -> u64 {
    let cur_mb = bytes_to_mb(cur_bytes);
    let mut clamp = true;
    let mut target = if settings.size_mb > 0 {
        settings.size_mb
    } else if settings.size_percent > 0 {
        mem_total / 1024 * settings.size_percent / 100
    } else {
        clamp = false;
        let mut value = cur_mb;
        if value == 0 {
            value = mem_total / 1024 * 50 / 100;
            clamp = true;
        }
        value
    };
    if clamp {
        let min = 256;
        let max = mem_total / 1024 * 2;
        if target < min && (max == 0 || max >= min) {
            target = min;
        }
        if max > 0 && target > max {
            target = max;
        }
    }
    if target == 0 {
        0
    } else {
        target
    }
}

#[derive(Clone)]
struct SwapInfo {
    filename: String,
    size_kb: u64,
    used_kb: u64,
    priority: String,
}

fn swap_info(env: &Env, dev: &str) -> Option<SwapInfo> {
    let text = sys::read_to_string(&env.swaps_file)?;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 5 {
            continue;
        }
        let name = Path::new(fields[0])
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name == dev {
            return Some(SwapInfo {
                filename: fields[0].to_string(),
                size_kb: parse_digits(fields[2]).unwrap_or(0),
                used_kb: parse_digits(fields[3]).unwrap_or(0),
                priority: fields[4].to_string(),
            });
        }
    }
    None
}

fn vm_path(env: &Env, key: &str) -> PathBuf {
    let name = match key {
        "page_cluster" => "page-cluster",
        other => other,
    };
    env.vm_dir.join(name)
}

fn vm_config<'a>(settings: &'a Settings, key: &str) -> &'a str {
    match key {
        "swappiness" => &settings.swappiness,
        "page_cluster" => &settings.page_cluster,
        "vfs_cache_pressure" => &settings.vfs_cache_pressure,
        "watermark_boost_factor" => &settings.watermark_boost_factor,
        "watermark_scale_factor" => &settings.watermark_scale_factor,
        _ => "",
    }
}

fn vm_valid(key: &str, value: &str) -> bool {
    let Some(number) = parse_digits(value) else {
        return false;
    };
    match key {
        "swappiness" => number <= 200,
        "page_cluster" => number <= 6,
        "vfs_cache_pressure" => number <= 1000,
        "watermark_boost_factor" | "watermark_scale_factor" => number <= 1_000_000,
        _ => false,
    }
}

fn save_vm_original(env: &Env, key: &str) {
    let path = vm_path(env, key);
    if !path.exists() {
        return;
    }
    let mut text = sys::read_to_string(&env.orig_vm).unwrap_or_default();
    if text
        .lines()
        .any(|line| line.starts_with(&format!("{key}=")))
    {
        return;
    }
    let Some(value) = sys::read_trim(&path) else {
        return;
    };
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return;
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{key}={value}\n"));
    let _ = sys::write_atomic(&env.orig_vm, text.as_bytes());
}

fn apply_vm(env: &Env, settings: &Settings) {
    for key in VM_KEYS {
        let want = vm_config(settings, key);
        if want.is_empty() {
            continue;
        }
        if !vm_valid(key, want) {
            log(env, &format!("vm {key}={want} invalid, skipped"));
            continue;
        }
        let path = vm_path(env, key);
        if !path.exists() {
            continue;
        }
        let current = sys::read_trim(&path).unwrap_or_default();
        if current == want {
            continue;
        }
        save_vm_original(env, key);
        if fs::write(&path, format!("{want}\n")).is_ok() {
            log(
                env,
                &format!(
                    "vm {key}: {} -> {want}",
                    if current.is_empty() {
                        "?"
                    } else {
                        current.as_str()
                    }
                ),
            );
        } else {
            log(env, &format!("vm {key} write failed"));
        }
    }
}

fn vm_ok(env: &Env, settings: &Settings) -> Option<String> {
    for key in VM_KEYS {
        let want = vm_config(settings, key);
        if want.is_empty() {
            continue;
        }
        let path = vm_path(env, key);
        if !path.exists() {
            continue;
        }
        let current = sys::read_trim(&path).unwrap_or_default();
        if current != want {
            return Some(key.to_string());
        }
    }
    None
}

fn restore_vm(env: &Env) {
    let Some(text) = sys::read_to_string(&env.orig_vm) else {
        return;
    };
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            let path = vm_path(env, key);
            if !path.exists() {
                continue;
            }
            if fs::write(&path, format!("{value}\n")).is_ok() {
                log(env, &format!("vm {key} restored to {value}"));
            }
        }
    }
    let _ = fs::remove_file(&env.orig_vm);
}
fn run_capture(program: &str, args: &[&str]) -> String {
    match sys::command_timeout(program, args, Duration::from_secs(30)) {
        Some(output) => {
            let text = String::from_utf8_lossy(&output.stdout);
            text.replace('\r', "").trim_end_matches('\n').to_string()
        }
        None => String::new(),
    }
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    matches!(
        sys::command_timeout(program, args, Duration::from_secs(30)),
        Some(output) if output.status.success()
    )
}

fn getprop(env: &Env, key: &str) -> String {
    run_capture(&env.getprop, &[key])
}

fn lmkd_running(env: &Env) -> bool {
    getprop(env, "init.svc.lmkd") == "running"
}

fn lmkd_restart(env: &Env) -> bool {
    if succeeds(&env.setprop, &["ctl.restart", "lmkd"]) {
        log(env, "lmkd restarted");
        return true;
    }
    let stopped = succeeds(&env.setprop, &["ctl.stop", "lmkd"]);
    thread::sleep(Duration::from_millis(500));
    let started = succeeds(&env.setprop, &["ctl.start", "lmkd"]);
    if stopped && started {
        log(env, "lmkd restarted via stop/start");
        true
    } else {
        log(env, "lmkd restart failed");
        false
    }
}

fn lmkd_setprop(env: &Env, prop: &str, value: &str) -> bool {
    let Some(resetprop) = &env.resetprop else {
        log(env, "resetprop not found");
        return false;
    };
    if !value.is_empty() {
        if succeeds(resetprop, &["-n", prop, value]) {
            log(env, &format!("lmkd {prop}={value}"));
            return true;
        }
    } else if succeeds(resetprop, &["--delete", prop]) || succeeds(resetprop, &["-n", prop, ""]) {
        log(env, &format!("lmkd {prop} reset"));
        return true;
    }
    log(env, &format!("lmkd {prop} write failed"));
    false
}

fn preset_incomplete(settings: &Settings) -> bool {
    [
        "LMKD_USE_PSI",
        "LMKD_SWAP_FREE_LOW",
        "LMKD_PSI_PARTIAL_MS",
        "LMKD_PSI_COMPLETE_MS",
        "LMKD_CRITICAL_UPGRADE",
        "LMKD_USE_MINFREE",
    ]
    .iter()
    .any(|key| settings.lmkd_value(key).is_empty())
}

fn lmkd_save_original(env: &Env, settings: &Settings) -> Result<()> {
    let mut existing = sys::read_to_string(&env.lmkd_orig).unwrap_or_default();
    for key in LMKD_KEYS {
        let value = settings.lmkd_value(key);
        if value.is_empty() {
            continue;
        }
        let prop = lmkd_prop(key);
        if existing
            .lines()
            .any(|line| line.starts_with(&format!("{prop}=")))
        {
            continue;
        }
        let current = getprop(env, prop);
        if !existing.is_empty() && !existing.ends_with('\n') {
            existing.push('\n');
        }
        existing.push_str(&format!("{prop}={current}\n"));
    }
    sys::write_atomic(&env.lmkd_orig, existing.as_bytes())?;
    sys::set_mode(&env.lmkd_orig, 0o600);
    Ok(())
}

fn lmkd_restore_impl(env: &Env) -> bool {
    let mut restored = false;
    if let Some(text) = sys::read_to_string(&env.lmkd_orig) {
        let mut failed = false;
        for line in text.lines() {
            let Some((prop, value)) = line.split_once('=') else {
                continue;
            };
            if prop.is_empty() {
                continue;
            }
            if lmkd_setprop(env, prop, value) {
                restored = true;
            } else {
                failed = true;
            }
        }
        if failed {
            log(env, "lmkd restore incomplete; keeping original");
            return false;
        }
        let _ = fs::remove_file(&env.lmkd_orig);
    }
    if restored {
        if lmkd_running(env) {
            lmkd_restart(env);
        }
        log(env, "lmkd restored");
    } else {
        log(env, "no saved lmkd properties to restore");
    }
    true
}

fn apply_lmkd_preset(env: &Env, name: &str, quiet: bool) -> Result<i32> {
    let (preset, swap_low, partial, complete) = match name {
        "light" => ("light", "5", "100", "1000"),
        "balanced" => ("balanced", "3", "150", "1200"),
        "aggressive" => ("aggressive", "2", "200", "1500"),
        "custom" => {
            save_key(env, "LMKD_PRESET", "custom")?;
            if !quiet {
                println!("ok");
            }
            return Ok(0);
        }
        _ => {
            eprintln!("unknown preset: {name}");
            return Ok(2);
        }
    };
    let _ = sys::ensure_dir(&env.data_dir);
    if !env.conf.exists() {
        write_defaults(env)?;
    }
    let mut config = Config::load(&env.conf);
    config.set("LMKD_PRESET", preset);
    config.set("LMKD_USE_PSI", "true");
    config.set("LMKD_SWAP_FREE_LOW", swap_low);
    config.set("LMKD_PSI_PARTIAL_MS", partial);
    config.set("LMKD_PSI_COMPLETE_MS", complete);
    config.set("LMKD_CRITICAL_UPGRADE", "false");
    config.set("LMKD_USE_MINFREE", "false");
    for key in [
        "LMKD_THR_MIN",
        "LMKD_THR_MAX",
        "LMKD_UPGRADE_PRESSURE",
        "LMKD_DOWNGRADE_PRESSURE",
        "LMKD_KILL_HEAVIEST",
        "LMKD_KILL_TIMEOUT_MS",
    ] {
        config.set(key, "");
    }
    config.save()?;
    sys::set_mode(&env.conf, 0o600);
    if !quiet {
        println!("ok");
    }
    Ok(0)
}

fn lmkd_apply(env: &Env, mode: &str) -> Result<i32> {
    let mut settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    if settings.lmkd_enabled && settings.lmkd_preset != "custom" && preset_incomplete(&settings) {
        log(
            env,
            &format!(
                "lmkd preset {} is incomplete; filling",
                settings.lmkd_preset
            ),
        );
        let _ = apply_lmkd_preset(env, &settings.lmkd_preset, true);
        settings = load(env);
    }
    if !settings.lmkd_enabled {
        let _ = fs::remove_file(&env.lmkd_restart_flag);
        if mode == "--boot" || mode == "--late" {
            log(env, "lmkd disabled, skip");
            return Ok(0);
        }
        if !lmkd_restore_impl(env) {
            eprintln!("lmkd restore incomplete");
            return Ok(1);
        }
        println!("ok");
        return Ok(0);
    }
    if (mode == "--boot" || mode == "--late") && !settings.lmkd_auto_start {
        let _ = fs::remove_file(&env.lmkd_restart_flag);
        log(env, "lmkd auto_start off, skip");
        return Ok(0);
    }

    let was_running = lmkd_running(env);
    lmkd_save_original(env, &settings)?;
    for key in LMKD_KEYS {
        let value = settings.lmkd_value(key);
        if value.is_empty() {
            continue;
        }
        let prop = lmkd_prop(key);
        if !lmkd_setprop(env, prop, value) {
            log(env, &format!("lmkd {key} apply failed"));
        }
    }

    if mode == "--boot" {
        if was_running {
            let _ = sys::write_atomic(&env.lmkd_restart_flag, b"");
            log(env, "lmkd applied; restart deferred to service.sh");
        } else {
            log(env, "lmkd applied; lmkd will read properties at start");
        }
    } else if mode == "--late" {
        if env.lmkd_restart_flag.exists() && lmkd_running(env) {
            let _ = fs::remove_file(&env.lmkd_restart_flag);
            lmkd_restart(env);
        } else {
            let _ = fs::remove_file(&env.lmkd_restart_flag);
            log(env, "lmkd applied; restart not needed");
        }
    } else {
        let _ = fs::remove_file(&env.lmkd_restart_flag);
        if lmkd_running(env) {
            lmkd_restart(env);
        }
    }
    log(
        env,
        &format!("lmkd applied: preset {}", settings.lmkd_preset),
    );
    println!("ok");
    Ok(0)
}

fn lmkd_applied(env: &Env, settings: &Settings) -> (bool, String) {
    if !settings.lmkd_enabled {
        return (true, String::new());
    }
    if settings.lmkd_preset != "custom" && preset_incomplete(settings) {
        return (false, "LMKD_PRESET".to_string());
    }
    for key in LMKD_KEYS {
        let value = settings.lmkd_value(key);
        if value.is_empty() {
            continue;
        }
        let prop = lmkd_prop(key);
        if getprop(env, prop) != value {
            return (false, key.to_string());
        }
    }
    (true, String::new())
}

fn lmkd_status(env: &Env, settings: &Settings) {
    let running = lmkd_running(env);
    let (applied, fail_key) = lmkd_applied(env, settings);
    println!("lmkd_running={}", u8::from(running));
    println!("lmkd_enabled={}", settings.lmkd_enabled);
    println!("lmkd_preset={}", settings.lmkd_preset);
    println!("lmkd_auto_start={}", settings.lmkd_auto_start);
    println!("lmkd_applied={}", u8::from(applied));
    println!("lmkd_fail_key={fail_key}");
    for key in LMKD_KEYS {
        let lower = key.to_ascii_lowercase();
        let name = lower.strip_prefix("lmkd_").unwrap_or(&lower);
        println!("lmkd_{name}={}", settings.lmkd_value(key));
    }
}

struct Original {
    device: String,
    disksize: u64,
    mem_limit: u64,
    algo: String,
    priority: String,
    active: bool,
}

fn is_signed_number(value: &str) -> bool {
    let rest = value.strip_prefix('-').unwrap_or(value);
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

fn save_original(env: &Env, settings: &Settings, device: &Device) -> Result<()> {
    if env.orig.exists() {
        return Ok(());
    }
    let info = swap_info(env, &device.dev);
    let priority = info
        .as_ref()
        .map(|info| info.priority.clone())
        .unwrap_or_else(|| settings.priority.to_string());
    let active = u8::from(info.is_some());
    let body = format!(
        "DEVICE={}\nDISKSIZE={}\nMEM_LIMIT={}\nALGO={}\nPRIORITY={}\nSWAP_ACTIVE={}\n",
        device.dev,
        disksize_bytes(device),
        mem_limit_bytes(device),
        current_algo(&read_name(device, "comp_algorithm")),
        priority,
        active
    );
    sys::write_atomic(&env.orig, body.as_bytes())?;
    sys::set_mode(&env.orig, 0o600);
    Ok(())
}

fn load_original(env: &Env) -> Option<Original> {
    let text = sys::read_to_string(&env.orig)?;
    let mut original = Original {
        device: String::new(),
        disksize: 0,
        mem_limit: 0,
        algo: String::new(),
        priority: "100".to_string(),
        active: false,
    };
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "DEVICE" => original.device = value.to_string(),
            "DISKSIZE" => {
                if let Some(number) = parse_digits(value) {
                    original.disksize = number;
                }
            }
            "MEM_LIMIT" => {
                if let Some(number) = parse_digits(value) {
                    original.mem_limit = number;
                }
            }
            "ALGO" => original.algo = value.to_string(),
            "PRIORITY" => {
                if is_signed_number(value) {
                    original.priority = value.to_string();
                }
            }
            "SWAP_ACTIVE" => match value {
                "0" => original.active = false,
                "1" => original.active = true,
                _ => {}
            },
            _ => {}
        }
    }
    Some(original)
}

fn algo_available(device: &Device, algo: &str) -> bool {
    available_algos(&read_name(device, "comp_algorithm"))
        .split_whitespace()
        .any(|candidate| candidate == algo)
}

fn set_algo(device: &Device, algo: &str) -> bool {
    if algo.is_empty() || !algo_available(device, algo) {
        return false;
    }
    if sys::write_file(
        &device.sys.join("comp_algorithm"),
        format!("{algo}\n").as_bytes(),
    )
    .is_err()
    {
        return false;
    }
    current_algo(&read_name(device, "comp_algorithm")) == algo
}

fn set_disksize(env: &Env, device: &Device, want: u64) -> bool {
    for attempt in 0..3 {
        if sys::write_file(&device.sys.join("disksize"), format!("{want}\n").as_bytes()).is_err() {
            return false;
        }
        let got = disksize_bytes(device);
        if got != 0 && bytes_close(got, want) {
            return true;
        }
        log(
            env,
            &format!("disksize requested {want}, got {got} (try {})", attempt + 1),
        );
        thread::sleep(Duration::from_secs(1));
    }
    false
}

fn set_mem_limit(device: &Device, value: u64) {
    let path = device.sys.join("mem_limit");
    if path.exists() {
        let _ = fs::write(path, format!("{value}\n"));
    }
}

fn apply_mem_limit(settings: &Settings, device: &Device) {
    if settings.mem_limit_mb > 0 {
        set_mem_limit(device, mb_to_bytes(settings.mem_limit_mb));
    }
}

fn apply_algo(
    env: &Env,
    settings: &Settings,
    device: &Device,
    target: &str,
    fallback: &str,
) -> Result<bool> {
    if target.is_empty() {
        return Ok(true);
    }
    if set_algo(device, target) {
        return Ok(true);
    }
    log(env, &format!("algo {target} not applied"));
    if settings.algo == "auto" && !fallback.is_empty() {
        log(env, &format!("auto fallback to {fallback}"));
    }
    Ok(false)
}

fn reset_device(env: &Env, device: &Device) -> bool {
    if let Some(binary) = &env.reset_bin {
        let sys_path = device.sys.to_string_lossy().into_owned();
        let node = device.node.to_string_lossy().into_owned();
        if !succeeds(binary, &[sys_path.as_str(), node.as_str()]) {
            return false;
        }
    } else if sys::write_file(&device.sys.join("reset"), b"1\n").is_err() {
        return false;
    }
    for _ in 0..20 {
        if disksize_bytes(device) == 0 {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    log(env, "reset did not clear disksize");
    false
}

fn swapoff(env: &Env, device: &Device) -> bool {
    let Some(info) = swap_info(env, &device.dev) else {
        return true;
    };
    if succeeds(&env.swapoff, &[info.filename.as_str()]) {
        log(env, &format!("swapoff {}", info.filename));
        true
    } else {
        log(env, &format!("swapoff {} failed", info.filename));
        false
    }
}

fn mkswap(env: &Env, device: &Device) -> bool {
    let node = device.node.to_string_lossy().into_owned();
    if succeeds(&env.mkswap, &[node.as_str()]) {
        log(env, &format!("mkswap {node}"));
        true
    } else {
        log(env, &format!("mkswap {node} failed"));
        false
    }
}

fn swapon(env: &Env, device: &Device, priority: &str) -> bool {
    let node = device.node.to_string_lossy().into_owned();
    if priority.starts_with('-') {
        // Negative priorities are assigned by the kernel; swapon -p only
        // accepts 0..32767.
        if succeeds(&env.swapon, &[node.as_str()]) {
            log(env, &format!("swapon {node} (system priority)"));
            return true;
        }
    } else {
        if succeeds(&env.swapon, &["-p", priority, node.as_str()]) {
            log(env, &format!("swapon {node} priority {priority}"));
            return true;
        }
        if succeeds(&env.swapon, &[node.as_str()]) {
            log(env, &format!("swapon {node} (priority ignored)"));
            return true;
        }
    }
    log(env, &format!("swapon {node} failed"));
    false
}

fn rollback_apply(env: &Env, device: &Device) {
    if !env.orig.exists() {
        return;
    }
    if restore_original(env, device) {
        log(env, "apply failed; restored the saved system state");
    } else {
        log(env, "apply failed; rollback to the saved state also failed");
    }
}

fn configure_zram(
    env: &Env,
    settings: &Settings,
    device: &Device,
    target_size: u64,
    target_bytes: u64,
    target_algorithm: &mut String,
    current_algorithm: &str,
) -> Result<bool> {
    if settings.algo != "auto" && *target_algorithm != settings.algo {
        log(
            env,
            &format!(
                "algo {} unavailable, using {target_algorithm}",
                settings.algo
            ),
        );
    }
    if !apply_algo(env, settings, device, target_algorithm, current_algorithm)?
        && settings.algo == "auto"
        && !current_algorithm.is_empty()
    {
        *target_algorithm = current_algorithm.to_string();
    }
    apply_mem_limit(settings, device);
    if !set_disksize(env, device, target_bytes) {
        log(env, &format!("disksize {target_size} MB failed"));
        return Ok(false);
    }
    Ok(true)
}

fn apply_zram(env: &Env, settings: &Settings, device: &Device) -> Result<bool> {
    let mem_total = mem_total_kb(env);
    let target_size = target_mb(settings, mem_total, disksize_bytes(device));
    let available = available_algos(&read_name(device, "comp_algorithm"));
    let mut target_algorithm = target_algo(settings, &available);
    let target_bytes = mb_to_bytes(target_size);
    if target_size == 0 {
        log(env, "target size is 0");
        return Ok(false);
    }
    let current_mb = bytes_to_mb(disksize_bytes(device));
    let current_algorithm = current_algo(&read_name(device, "comp_algorithm"));
    let current_limit = bytes_to_mb(mem_limit_bytes(device));

    let size_diff = !size_close(current_mb, target_size);
    let algo_diff = current_algorithm != target_algorithm;
    let limit_diff = settings.mem_limit_mb > 0
        && device.sys.join("mem_limit").exists()
        && settings.mem_limit_mb != current_limit;
    // Once swap is off, a later failure must not leave the device without
    // swap on low-RAM devices, so the caller rolls back to the saved state.
    let mut swapped_off = false;

    if let Some(info) = swap_info(env, &device.dev) {
        if !size_diff && !algo_diff {
            if info.priority != settings.priority.to_string() {
                // Priority is a swapon parameter, not a device setting, so a
                // reset is unnecessary: swapoff then swapon with the new -p.
                if !swapoff(env, device) {
                    return Ok(false);
                }
                let priority = settings.priority.to_string();
                let switched = swapon(env, device, &priority)
                    || (mkswap(env, device) && swapon(env, device, &priority));
                if !switched {
                    rollback_apply(env, device);
                    return Ok(false);
                }
                if limit_diff {
                    apply_mem_limit(settings, device);
                }
                log(env, &format!("priority updated to {priority}"));
                return Ok(true);
            }
            if limit_diff {
                apply_mem_limit(settings, device);
                log(
                    env,
                    &format!("mem_limit updated to {}MB", settings.mem_limit_mb),
                );
            } else {
                log(
                    env,
                    &format!("already applied: {target_size}MB {target_algorithm}"),
                );
            }
            return Ok(true);
        }
        if !swapoff(env, device) {
            return Ok(false);
        }
        swapped_off = true;
        if !reset_device(env, device) {
            rollback_apply(env, device);
            return Ok(false);
        }
        if !configure_zram(
            env,
            settings,
            device,
            target_size,
            target_bytes,
            &mut target_algorithm,
            &current_algorithm,
        )? {
            rollback_apply(env, device);
            return Ok(false);
        }
    } else if size_diff || algo_diff {
        if current_mb > 0 && !reset_device(env, device) {
            return Ok(false);
        }
        if !configure_zram(
            env,
            settings,
            device,
            target_size,
            target_bytes,
            &mut target_algorithm,
            &current_algorithm,
        )? {
            return Ok(false);
        }
    } else {
        apply_mem_limit(settings, device);
    }

    if !mkswap(env, device) {
        if swapped_off {
            rollback_apply(env, device);
        }
        return Ok(false);
    }
    if !swapon(env, device, &settings.priority.to_string()) {
        if swapped_off {
            rollback_apply(env, device);
        }
        return Ok(false);
    }
    let delay = sys::env_string("ZRAM_POST_CHECK_DELAY", "1")
        .parse::<u64>()
        .unwrap_or(1);
    if delay > 0 {
        thread::sleep(Duration::from_secs(delay));
    }
    let final_size = disksize_bytes(device);
    if !bytes_close(final_size, target_bytes) {
        log(
            env,
            &format!("post-check: disksize is {final_size}, expected {target_bytes}"),
        );
    }
    log(
        env,
        &format!(
            "applied {target_size}MB {target_algorithm} on {}",
            device.dev
        ),
    );
    Ok(true)
}

fn disable_impl(env: &Env, device: &Device) -> bool {
    if !device.supported {
        restore_vm(env);
        return true;
    }
    if !swapoff(env, device) {
        return false;
    }
    let reset_ok = reset_device(env, device);
    restore_vm(env);
    log(env, &format!("swap disabled on {}", device.dev));
    reset_ok
}

fn restore_original(env: &Env, device: &Device) -> bool {
    let Some(original) = load_original(env) else {
        return false;
    };
    if !swapoff(env, device) {
        return false;
    }
    if !reset_device(env, device) {
        return false;
    }
    if !original.algo.is_empty()
        && algo_available(device, &original.algo)
        && !set_algo(device, &original.algo)
    {
        log(env, &format!("restore algo {} failed", original.algo));
    }
    if original.disksize != 0 {
        set_mem_limit(device, original.mem_limit);
        if !set_disksize(env, device, original.disksize) {
            log(env, "restore disksize failed");
            return false;
        }
    }
    if original.active && original.disksize != 0 {
        if !mkswap(env, device) {
            return false;
        }
        if !swapon(env, device, &original.priority) {
            return false;
        }
    }
    restore_vm(env);
    log(
        env,
        &format!("restored original zram state on {}", device.dev),
    );
    true
}

fn vendor_service(env: &Env, settings: &Settings) -> String {
    if settings.vendor_swap_service != "auto" {
        return settings.vendor_swap_service.clone();
    }
    let dump = run_capture(&env.getprop, &[]);
    for line in dump.lines() {
        if let Some(rest) = line.strip_prefix("[init.svc.") {
            if let Some((name, _)) = rest.split_once("]: [") {
                if name.contains("swap") {
                    return name.to_string();
                }
            }
        }
    }
    for candidate in [
        "vendor.swap-hal",
        "vendor.xiaomi.hardware.swap-service",
        "miui-swap",
        "miui.memory.swap",
        "vendor.miui.swap",
        "swap-hal",
    ] {
        if !getprop(env, &format!("init.svc.{candidate}")).is_empty() {
            return candidate.to_string();
        }
    }
    "vendor.swap-hal".to_string()
}

fn vendor_state(env: &Env, service: &str) -> String {
    getprop(env, &format!("init.svc.{service}"))
}

fn vendor_swap(env: &Env, service: &str) -> String {
    let state = vendor_state(env, service);
    if state == "running" || state == "restarting" {
        return "1".to_string();
    }
    if sys::command_exists("pidof") {
        if succeeds("pidof", &["vendor.xiaomi.hardware.swap-service"])
            || succeeds("pidof", &[service])
        {
            return "1".to_string();
        }
        return "0".to_string();
    }
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Some(parts) = sys::read_cmdline(&entry.path().join("cmdline")) {
                let cmdline = parts.join(" ");
                if cmdline.contains("swap-service") || cmdline.contains("MiuiIntegratedMemorySwap")
                {
                    return "1".to_string();
                }
            }
        }
    }
    "0".to_string()
}

fn vendor_stop(env: &Env, settings: &Settings, quiet: bool) -> bool {
    let service = vendor_service(env, settings);
    if succeeds(&env.setprop, &["ctl.stop", service.as_str()]) {
        log(env, &format!("stopped vendor swap service {service}"));
        if !quiet {
            println!("ok");
        }
        return true;
    }
    if succeeds(&env.stop_bin, &[service.as_str()]) {
        log(
            env,
            &format!("stopped vendor swap service {service} (stop)"),
        );
        if !quiet {
            println!("ok");
        }
        return true;
    }
    log(
        env,
        &format!("failed to stop vendor swap service {service}"),
    );
    if !quiet {
        eprintln!("failed to stop {service}");
    }
    false
}

fn vendor_start(env: &Env, settings: &Settings, quiet: bool) -> bool {
    let service = vendor_service(env, settings);
    if succeeds(&env.setprop, &["ctl.start", service.as_str()]) {
        log(env, &format!("started vendor swap service {service}"));
        if !quiet {
            println!("ok");
        }
        return true;
    }
    if succeeds(&env.start_bin, &[service.as_str()]) {
        log(
            env,
            &format!("started vendor swap service {service} (start)"),
        );
        if !quiet {
            println!("ok");
        }
        return true;
    }
    log(
        env,
        &format!("failed to start vendor swap service {service}"),
    );
    if !quiet {
        eprintln!("failed to start {service}");
    }
    false
}

fn vendor_apply(env: &Env, settings: &Settings) -> Result<i32> {
    if !settings.stop_vendor_swap {
        return Ok(0);
    }
    if !vendor_stop(env, settings, true) {
        log(env, "vendor swap stop failed");
    }
    Ok(0)
}

struct AppliedInput {
    configured: bool,
    enabled: bool,
    supported: bool,
    swap_active: bool,
    cur_mb: u64,
    target_mb: u64,
    cur_algo: String,
    target_algo: String,
    priority_ok: bool,
    ml_ok: bool,
    vm_ok: bool,
}

fn applied_from(input: &AppliedInput) -> (bool, &'static str) {
    if !input.configured && !input.enabled {
        return (false, "not_configured");
    }
    if input.enabled {
        if !input.supported {
            return (false, "unsupported");
        }
        if !input.swap_active {
            return (false, "swap_off");
        }
        if !size_close(input.cur_mb, input.target_mb) {
            return (false, "size");
        }
        if input.cur_algo != input.target_algo {
            return (false, "algo");
        }
        if !input.priority_ok {
            return (false, "priority");
        }
        if !input.ml_ok {
            return (false, "mem_limit");
        }
        if !input.vm_ok {
            return (false, "vm");
        }
        (true, "ok")
    } else if !input.supported || !input.swap_active {
        (true, "ok")
    } else {
        (false, "swap_on")
    }
}

fn stat_field(device: &Device, index: usize) -> String {
    let mut raw = read_name(device, "mm_stat");
    if raw.is_empty() {
        raw = read_name(device, "stat");
    }
    raw.split_whitespace()
        .nth(index.saturating_sub(1))
        .unwrap_or("")
        .to_string()
}

fn mem_used_bytes(device: &Device) -> u64 {
    let value = read_name(device, "mem_used");
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
        return parse_digits(&value).unwrap_or(0);
    }
    parse_digits(&stat_field(device, 3)).unwrap_or(0)
}

fn devices(env: &Env) -> String {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&env.sys_block) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("zram") && entry.path().join("disksize").exists() {
                names.push(name);
            }
        }
    }
    names.sort();
    names.join(" ")
}

fn other_swap_kb(env: &Env) -> u64 {
    let Some(text) = sys::read_to_string(&env.swaps_file) else {
        return 0;
    };
    let mut total = 0;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        let name = Path::new(fields[0])
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !is_zram_name(&name) {
            total += parse_digits(fields[2]).unwrap_or(0);
        }
    }
    total
}

fn status(env: &Env) {
    let settings = load(env);
    let device = resolve(env, &settings);
    let mem_total = mem_total_kb(env);
    let disksize = disksize_bytes(&device);
    let disksize_mb = bytes_to_mb(disksize);
    let target_size = target_mb(&settings, mem_total, disksize);
    let raw = read_name(&device, "comp_algorithm");
    let available = available_algos(&raw);
    let cur_algo = current_algo(&raw);
    let target_algorithm = target_algo(&settings, &available);
    let used = mem_used_bytes(&device);
    let orig = parse_digits(&stat_field(&device, 1)).unwrap_or(0);
    let compr = parse_digits(&stat_field(&device, 2)).unwrap_or(0);
    let ratio = if compr > 0 {
        format!("{:.2}", orig as f64 / compr as f64)
    } else {
        "0".to_string()
    };
    let info = swap_info(env, &device.dev);
    let swap_active = info.is_some();
    let (swap_total_mb, swap_used_mb) = match &info {
        Some(info) => (info.size_kb / 1024, info.used_kb / 1024),
        None => (0, 0),
    };
    let priority = info
        .as_ref()
        .map(|info| info.priority.clone())
        .unwrap_or_else(|| settings.priority.to_string());
    let mem_limit = mem_limit_bytes(&device);
    let ml_mb = bytes_to_mb(mem_limit);
    let orig_saved = env.orig.exists();
    let other_kb = other_swap_kb(env);
    let other_mb = other_kb / 1024;
    let other = u8::from(other_mb > 0);
    let ml_ok = !(settings.mem_limit_mb > 0
        && device.sys.join("mem_limit").exists()
        && ml_mb != settings.mem_limit_mb);
    let vm_fail = if settings.enabled {
        vm_ok(env, &settings)
    } else {
        None
    };
    let vm_ok_flag = vm_fail.is_none();
    let applied = applied_from(&AppliedInput {
        configured: settings.configured,
        enabled: settings.enabled,
        supported: device.supported,
        swap_active,
        cur_mb: disksize_mb,
        target_mb: target_size,
        cur_algo: cur_algo.clone(),
        target_algo: target_algorithm.clone(),
        priority_ok: info
            .as_ref()
            .map_or(true, |info| info.priority == settings.priority.to_string()),
        ml_ok,
        vm_ok: vm_ok_flag,
    });
    let service = vendor_service(env, &settings);
    let vswap = vendor_swap(env, &service);
    let vstate = vendor_state(env, &service);

    println!("supported={}", u8::from(device.supported));
    println!("configured={}", settings.configured);
    println!("enabled={}", settings.enabled);
    println!("device={}", device.dev);
    println!("device_cfg={}", settings.device);
    println!("device_node={}", device.node.display());
    println!("devices={}", devices(env));
    println!("mem_total_mb={}", mem_total / 1024);
    println!("size_percent={}", settings.size_percent);
    println!("size_mb={}", settings.size_mb);
    println!("target_mb={target_size}");
    println!("disksize_mb={disksize_mb}");
    println!("algo={}", settings.algo);
    println!("algo_effective={cur_algo}");
    println!("algo_target={target_algorithm}");
    println!("algo_available={available}");
    println!("mem_used_mb={}", bytes_to_mb(used));
    println!("mem_limit_mb={ml_mb}");
    println!("orig_mb={}", bytes_to_mb(orig));
    println!("compr_mb={}", bytes_to_mb(compr));
    println!("ratio={ratio}");
    println!("swap_active={}", u8::from(swap_active));
    println!("swap_total_mb={swap_total_mb}");
    println!("swap_used_mb={swap_used_mb}");
    println!("other_swap={other}");
    println!("other_swap_mb={other_mb}");
    println!("priority={priority}");
    println!("priority_cfg={}", settings.priority);
    println!("mem_limit_cfg_mb={}", settings.mem_limit_mb);
    println!("swappiness={}", settings.swappiness);
    println!("page_cluster={}", settings.page_cluster);
    println!("vfs_cache_pressure={}", settings.vfs_cache_pressure);
    println!("watermark_boost_factor={}", settings.watermark_boost_factor);
    println!("watermark_scale_factor={}", settings.watermark_scale_factor);
    println!("applied={}", u8::from(applied.0));
    println!("applied_reason={}", applied.1);
    println!("vm_fail_key={}", vm_fail.unwrap_or_default());
    println!("vendor_swap={vswap}");
    println!("vendor_swap_service={service}");
    println!("vendor_swap_state={vstate}");
    println!("vendor_swap_stop={}", settings.stop_vendor_swap);
    println!("original_saved={}", u8::from(orig_saved));
    lmkd_status(env, &settings);
    println!("version={}", sys::module_version());
}

fn cmd_status(env: &Env) -> Result<i32> {
    status(env);
    Ok(0)
}

fn cmd_enable(env: &Env) -> Result<i32> {
    let settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    let device = resolve(env, &settings);
    if !device.supported {
        eprintln!("zram not supported");
        return Ok(3);
    }
    save_original(env, &settings, &device)?;
    save_key(env, "ENABLED", "true")?;
    save_key(env, "CONFIGURED", "true")?;
    if !apply_zram(env, &settings, &device)? {
        eprintln!("apply failed");
        return Ok(1);
    }
    apply_vm(env, &settings);
    println!("ok");
    Ok(0)
}

fn cmd_disable(env: &Env) -> Result<i32> {
    let settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    let device = resolve(env, &settings);
    if device.supported {
        save_original(env, &settings, &device)?;
    }
    save_key(env, "ENABLED", "false")?;
    save_key(env, "CONFIGURED", "true")?;
    if device.supported {
        if !disable_impl(env, &device) {
            eprintln!("swapoff failed");
            return Ok(1);
        }
    } else {
        restore_vm(env);
    }
    println!("ok");
    Ok(0)
}

fn cmd_apply(env: &Env, mode: &str) -> Result<i32> {
    let settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    let device = resolve(env, &settings);
    if !settings.configured && !settings.enabled {
        log(env, "not configured, skip");
        return Ok(0);
    }
    if !device.supported {
        log(env, "zram not supported");
        if mode == "--boot" {
            return Ok(0);
        }
        eprintln!("zram not supported");
        return Ok(3);
    }
    if settings.enabled {
        save_original(env, &settings, &device)?;
        if !apply_zram(env, &settings, &device)? {
            eprintln!("apply failed");
            return Ok(1);
        }
        apply_vm(env, &settings);
    } else {
        if mode == "--boot" {
            // "Disable swap" lasts until the next boot; after a reboot the
            // ROM's own zram setup must be left alone.
            log(env, "disabled, skip at boot");
            return Ok(0);
        }
        save_original(env, &settings, &device)?;
        if !disable_impl(env, &device) {
            eprintln!("swapoff failed");
            return Ok(1);
        }
    }
    println!("ok");
    Ok(0)
}

fn cmd_restore(env: &Env) -> Result<i32> {
    let settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    let mut device = resolve(env, &settings);
    if !env.orig.exists() {
        save_key(env, "ENABLED", "false")?;
        save_key(env, "CONFIGURED", "true")?;
        eprintln!("no saved system state");
        return Ok(2);
    }
    // The saved state belongs to the device that was managed when it was
    // captured; restore there even if DEVICE changed since.
    if let Some(original) = load_original(env) {
        if !original.device.is_empty() && original.device != device.dev {
            device = device_by_name(env, &original.device);
        }
    }
    if !restore_original(env, &device) {
        eprintln!("restore failed");
        return Ok(1);
    }
    save_key(env, "ENABLED", "false")?;
    save_key(env, "CONFIGURED", "true")?;
    println!("ok");
    Ok(0)
}

fn cmd_uninstall(env: &Env) -> Result<i32> {
    let settings = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    let device = resolve(env, &settings);
    if device.supported {
        if swapoff(env, &device) {
            if !reset_device(env, &device) {
                log(env, "reset failed during uninstall");
            }
        } else {
            log(env, "swapoff failed during uninstall");
        }
    }
    if settings.stop_vendor_swap {
        let _ = vendor_start(env, &settings, true);
    }
    lmkd_restore_impl(env);
    restore_vm(env);
    log(env, "module removed: swap disabled");
    println!("ok");
    Ok(0)
}

fn valid_set_value(key: &str, value: &str) -> bool {
    match key {
        "ENABLED" | "CONFIGURED" => matches!(value, "true" | "false"),
        "SIZE_PERCENT" => digits_bounded(value, 100).is_some(),
        "SIZE_MB" | "MEM_LIMIT_MB" => digits_bounded(value, 2_097_152).is_some(),
        "PRIORITY" => digits_bounded(value, 32_767).is_some(),
        "SWAPPINESS"
        | "PAGE_CLUSTER"
        | "VFS_CACHE_PRESSURE"
        | "WATERMARK_BOOST_FACTOR"
        | "WATERMARK_SCALE_FACTOR" => {
            if value.is_empty() {
                true
            } else {
                let lower = key.to_ascii_lowercase();
                vm_valid(&lower, value)
            }
        }
        "LMKD_ENABLED" | "LMKD_AUTO_START" => matches!(value, "true" | "false"),
        "LMKD_PRESET" => matches!(value, "light" | "balanced" | "aggressive" | "custom"),
        "STOP_VENDOR_SWAP" => matches!(value, "true" | "false"),
        "VENDOR_SWAP_SERVICE" => valid_vendor_service(value),
        "LMKD_USE_PSI" | "LMKD_CRITICAL_UPGRADE" | "LMKD_KILL_HEAVIEST" | "LMKD_USE_MINFREE" => {
            matches!(value, "true" | "false" | "")
        }
        "LMKD_SWAP_FREE_LOW" => value.is_empty() || digits_bounded(value, 100).is_some(),
        "LMKD_PSI_PARTIAL_MS" | "LMKD_PSI_COMPLETE_MS" | "LMKD_KILL_TIMEOUT_MS" => {
            value.is_empty() || digits_bounded(value, 10_000).is_some()
        }
        "LMKD_THR_MIN" | "LMKD_THR_MAX" | "LMKD_UPGRADE_PRESSURE" | "LMKD_DOWNGRADE_PRESSURE" => {
            value.is_empty() || digits_bounded(value, 100).is_some()
        }
        "ALGO" => valid_algo(value),
        "DEVICE" => valid_device(value),
        _ => false,
    }
}

fn cmd_set(env: &Env, key: &str, value: &str) -> Result<i32> {
    if !KNOWN_SET_KEYS.contains(&key) {
        eprintln!("unknown key: {key}");
        return Ok(2);
    }
    if !valid_set_value(key, value) {
        eprintln!("bad value for {key}");
        return Ok(2);
    }
    save_key(env, key, value)?;
    match key {
        "SIZE_MB" => save_key(env, "SIZE_PERCENT", "0")?,
        "SIZE_PERCENT" => save_key(env, "SIZE_MB", "0")?,
        "ENABLED" => save_key(env, "CONFIGURED", "true")?,
        _ => {}
    }
    if LMKD_KEYS.contains(&key) {
        save_key(env, "LMKD_PRESET", "custom")?;
    }
    println!("ok");
    Ok(0)
}

fn cmd_preset(env: &Env, name: &str) -> Result<i32> {
    let percent = match name {
        "economy" => 25,
        "balanced" => 50,
        "aggressive" => 75,
        "full" => 100,
        "system" => 0,
        _ => {
            eprintln!("unknown preset: {name}");
            return Ok(2);
        }
    };
    save_key(env, "SIZE_PERCENT", &percent.to_string())?;
    save_key(env, "SIZE_MB", "0")?;
    println!("ok");
    Ok(0)
}

fn cmd_lmkd_preset(env: &Env, name: &str) -> Result<i32> {
    apply_lmkd_preset(env, name, false)
}

fn cmd_lmkd_restore(env: &Env) -> Result<i32> {
    let _ = load(env);
    let _ = sys::ensure_dir(&env.data_dir);
    if !lmkd_restore_impl(env) {
        eprintln!("lmkd restore incomplete");
        return Ok(1);
    }
    save_key(env, "LMKD_ENABLED", "false")?;
    save_key(env, "LMKD_AUTO_START", "false")?;
    println!("ok");
    Ok(0)
}

fn cmd_log(env: &Env, count: &str) -> Result<i32> {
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
        "enable"
            | "disable"
            | "apply"
            | "set"
            | "preset"
            | "restore"
            | "uninstall"
            | "lmkd-preset"
            | "lmkd-apply"
            | "lmkd-restore"
            | "vendor-stop"
            | "vendor-start"
            | "vendor-apply"
    );
    let _lock = if mutating {
        match LockDir::acquire(&env) {
            Some(lock) => Some(lock),
            None => {
                eprintln!("busy: another zram operation is running");
                return Ok(3);
            }
        }
    } else {
        None
    };

    match command {
        "status" => cmd_status(&env),
        "enable" => cmd_enable(&env),
        "disable" => cmd_disable(&env),
        "apply" => cmd_apply(&env, rest.first().map(String::as_str).unwrap_or("")),
        "set" => cmd_set(
            &env,
            rest.first().map(String::as_str).unwrap_or(""),
            rest.get(1).map(String::as_str).unwrap_or(""),
        ),
        "preset" => cmd_preset(&env, rest.first().map(String::as_str).unwrap_or("")),
        "restore" => cmd_restore(&env),
        "uninstall" => cmd_uninstall(&env),
        "lmkd-preset" => cmd_lmkd_preset(&env, rest.first().map(String::as_str).unwrap_or("")),
        "lmkd-apply" => lmkd_apply(&env, rest.first().map(String::as_str).unwrap_or("")),
        "lmkd-restore" => cmd_lmkd_restore(&env),
        "vendor-stop" => {
            let settings = load(&env);
            let _ = sys::ensure_dir(&env.data_dir);
            if vendor_stop(&env, &settings, false) {
                Ok(0)
            } else {
                Ok(1)
            }
        }
        "vendor-start" => {
            let settings = load(&env);
            let _ = sys::ensure_dir(&env.data_dir);
            if vendor_start(&env, &settings, false) {
                Ok(0)
            } else {
                Ok(1)
            }
        }
        "vendor-apply" => {
            let settings = load(&env);
            let _ = sys::ensure_dir(&env.data_dir);
            vendor_apply(&env, &settings)
        }
        "_bytes-to-mb" => {
            let value = rest
                .first()
                .and_then(|value| parse_digits(value))
                .unwrap_or(0);
            println!("{}", bytes_to_mb(value));
            Ok(0)
        }
        "_mb-to-bytes" => {
            let value = rest
                .first()
                .and_then(|value| parse_digits(value))
                .unwrap_or(0);
            println!("{}", mb_to_bytes(value));
            Ok(0)
        }
        "log" => cmd_log(&env, rest.first().map(String::as_str).unwrap_or("200")),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_sizes_without_32bit_overflow() {
        assert_eq!(bytes_to_mb(5_925_502_976), 5_651);
        assert_eq!(mb_to_bytes(5_672), 5_947_523_072);
        assert!(size_close(4_075, 4_096));
        assert!(!size_close(1_024, 4_096));
    }

    #[test]
    fn computes_target_size_and_clamps() {
        let mut settings = Settings::defaults();
        assert_eq!(target_mb(&settings, 8_388_608, 0), 4_096);
        settings.size_mb = 2_048;
        assert_eq!(target_mb(&settings, 8_388_608, 0), 2_048);
        settings.size_mb = 0;
        settings.size_percent = 0;
        assert_eq!(target_mb(&settings, 8_388_608, 12_884_901_888), 12_288);
        assert_eq!(target_mb(&settings, 8_388_608, 0), 4_096);
        settings.size_percent = 1;
        assert_eq!(target_mb(&settings, 1_048_576, 0), 256);
        settings.size_percent = 50;
        settings.size_mb = 999_999;
        assert_eq!(target_mb(&settings, 8_388_608, 0), 16_384);
    }

    #[test]
    fn selects_algorithms() {
        assert_eq!(available_algos("lzo lz4 [zstd]"), "lzo lz4 zstd");
        assert_eq!(current_algo("lzo lz4 [zstd]"), "zstd");
        let settings = Settings::defaults();
        assert_eq!(target_algo(&settings, "lzo lz4 zstd"), "zstd");
        assert_eq!(target_algo(&settings, "lzo lz4"), "lz4");
    }

    #[test]
    fn explains_applied_state() {
        let mut input = AppliedInput {
            configured: false,
            enabled: false,
            supported: true,
            swap_active: false,
            cur_mb: 0,
            target_mb: 4_096,
            cur_algo: "zstd".to_string(),
            target_algo: "zstd".to_string(),
            priority_ok: true,
            ml_ok: true,
            vm_ok: true,
        };
        assert_eq!(applied_from(&input), (false, "not_configured"));
        input.configured = true;
        input.enabled = true;
        input.supported = false;
        assert_eq!(applied_from(&input), (false, "unsupported"));
        input.supported = true;
        assert_eq!(applied_from(&input), (false, "swap_off"));
        input.swap_active = true;
        input.cur_mb = 1_024;
        assert_eq!(applied_from(&input), (false, "size"));
        input.cur_mb = 4_096;
        input.cur_algo = "lz4".to_string();
        assert_eq!(applied_from(&input), (false, "algo"));
        input.cur_algo = "zstd".to_string();
        input.priority_ok = false;
        assert_eq!(applied_from(&input), (false, "priority"));
        input.priority_ok = true;
        input.ml_ok = false;
        assert_eq!(applied_from(&input), (false, "mem_limit"));
        input.ml_ok = true;
        input.vm_ok = false;
        assert_eq!(applied_from(&input), (false, "vm"));
        input.vm_ok = true;
        assert_eq!(applied_from(&input), (true, "ok"));
        input.enabled = false;
        assert_eq!(applied_from(&input), (false, "swap_on"));
        input.supported = false;
        assert_eq!(applied_from(&input), (true, "ok"));
    }
}
