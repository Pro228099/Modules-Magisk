//! Notification scheduler: `notif-ctl`, `notif-scheduler` and
//! `notif-supervisor` share the schedule engine.

use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Result;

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

struct Env {
    data_dir: PathBuf,
    config: PathBuf,
    state: PathBuf,
    baseline: PathBuf,
    ringer_cache: PathBuf,
    log: PathBuf,
    lock: PathBuf,
    old_module_dir: PathBuf,
    cmd_log: PathBuf,
    dry_run: bool,
    cmd_bin: String,
    settings_bin: String,
    service_bin: String,
    getprop_bin: String,
    dumpsys_bin: String,
    test_dnd: String,
    test_ringer: String,
    test_now_min: String,
    test_weekday: String,
}

impl Env {
    fn new() -> Self {
        let data_dir = sys::env_path("NSS_DATA_DIR", format!("{}/notifications", sys::DATA_ROOT));
        Self {
            config: sys::env_path("NSS_CONFIG", data_dir.join("config")),
            state: sys::env_path("NSS_STATE", data_dir.join("state")),
            baseline: sys::env_path("NSS_BASELINE", data_dir.join("baseline")),
            ringer_cache: sys::env_path("NSS_RINGER_CACHE", data_dir.join("ringer.cache")),
            log: sys::env_path("NSS_LOG", data_dir.join("scheduler.log")),
            lock: sys::env_path("NSS_LOCK", data_dir.join("lock.flock")),
            old_module_dir: sys::env_path(
                "NSS_OLD_MODULE_DIR",
                "/data/adb/modules/notifications_scheduler",
            ),
            cmd_log: sys::env_path("NSS_CMD_LOG", "/dev/null"),
            dry_run: sys::env_string("NSS_DRY_RUN", "0") == "1",
            cmd_bin: sys::env_string("NSS_CMD_BIN", "cmd"),
            settings_bin: sys::env_string("NSS_SETTINGS_BIN", "settings"),
            service_bin: sys::env_string("NSS_SERVICE_BIN", "service"),
            getprop_bin: sys::env_string("NSS_GETPROP_BIN", "getprop"),
            dumpsys_bin: sys::env_string("NSS_DUMPSYS_BIN", "dumpsys"),
            test_dnd: sys::env_string("NSS_TEST_DND", ""),
            test_ringer: sys::env_string("NSS_TEST_RINGER", ""),
            test_now_min: sys::env_string("NSS_TEST_NOW_MIN", ""),
            test_weekday: sys::env_string("NSS_TEST_WEEKDAY", ""),
            data_dir,
        }
    }

    fn init_dirs(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        sys::set_mode(&self.data_dir, 0o700);
    }

    fn daemon_pid(&self) -> PathBuf {
        self.data_dir.join("daemon.pid")
    }

    fn supervisor_pid(&self) -> PathBuf {
        self.data_dir.join("supervisor.pid")
    }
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

fn succeeds(program: &str, args: &[&str]) -> bool {
    matches!(
        sys::command_timeout(program, args, Duration::from_secs(10)),
        Some(output) if output.status.success()
    )
}

fn log(env: &Env, message: &str) {
    sys::log_line(&env.log, message);
}

fn api(env: &Env) -> u32 {
    run_capture(&env.getprop_bin, &["ro.build.version.sdk"])
        .parse()
        .unwrap_or(0)
}

fn parse_time(value: &str) -> Option<u32> {
    let (hh, mm) = value.split_once(':')?;
    if hh.len() != 2 || mm.len() != 2 {
        return None;
    }
    let hour: u32 = hh.parse().ok()?;
    let minute: u32 = mm.parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

#[derive(Clone)]
struct Rule {
    enabled: bool,
    days: Vec<u32>,
    start: u32,
    end: u32,
    dnd: u8,
    ringer: u8,
}

fn parse_rule(line: &str) -> Option<Rule> {
    let fields: Vec<&str> = line.split('|').collect();
    if fields.len() != 5 && fields.len() != 6 {
        return None;
    }
    let enabled = match fields[0] {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let days_text = fields[1].replace(' ', "");
    if !days_text.chars().all(|c| c.is_ascii_digit() || c == ',') {
        return None;
    }
    let days: Vec<u32> = days_text
        .split(',')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u32>().ok())
        .filter(|day| (1..=7).contains(day))
        .collect();
    let start = parse_time(fields[2])?;
    let end = parse_time(fields[3])?;
    let (dnd, ringer) = if fields.len() == 5 {
        match fields[4] {
            "0" => (0, 0),
            // "Sound" and "Alarms only" were removed from the UI; map them to
            // what the WebUI shows: don't change / priority.
            "1" => (0, 0),
            "2" => (0, 2),
            "3" => (0, 1),
            "4" => (1, 0),
            "5" => (1, 0),
            "6" => (2, 0),
            _ => return None,
        }
    } else {
        let dnd: u8 = fields[4].parse().ok()?;
        let ringer: u8 = fields[5].parse().ok()?;
        if dnd > 3 || ringer > 3 {
            return None;
        }
        (dnd, ringer)
    };
    Some(Rule {
        enabled,
        days,
        start,
        end,
        dnd,
        ringer,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum RestoreMode {
    #[default]
    Baseline,
    Sound,
    Vibrate,
    Silent,
    Priority,
    Total,
}

impl RestoreMode {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "baseline" => Some(Self::Baseline),
            "sound" => Some(Self::Sound),
            "vibrate" => Some(Self::Vibrate),
            "silent" => Some(Self::Silent),
            "priority" => Some(Self::Priority),
            "total" => Some(Self::Total),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Sound => "sound",
            Self::Vibrate => "vibrate",
            Self::Silent => "silent",
            Self::Priority => "priority",
            Self::Total => "total",
        }
    }

    // Fixed (dnd, ringer) target in the same representation as rule actions;
    // `None` means the saved baseline.
    fn pair(self) -> Option<(u8, u8)> {
        match self {
            Self::Baseline => None,
            Self::Sound => Some((0, 3)),
            Self::Vibrate => Some((0, 2)),
            Self::Silent => Some((0, 1)),
            Self::Priority => Some((1, 0)),
            Self::Total => Some((2, 0)),
        }
    }
}

struct Scan {
    active_count: u32,
    desired_dnd: u8,
    desired_ringer: u8,
    rules_total: u32,
    rules_enabled: u32,
    now_min: u32,
    weekday: u32,
    lang: String,
    restore: bool,
    restore_mode: RestoreMode,
    enabled: bool,
    rules: Vec<Rule>,
}

fn load_time(env: &Env) -> (u32, u32, String) {
    let now_iso = sys::local_time()
        .map(|time| {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                time.year, time.month, time.day, time.hour, time.minute, time.second
            )
        })
        .unwrap_or_default();
    let mut now_min = 0;
    let mut weekday = 1;
    if let Some(time) = sys::local_time() {
        now_min = (time.hour * 60 + time.minute) as u32;
        weekday = if time.weekday == 0 {
            7
        } else {
            time.weekday as u32
        };
    }
    if !env.test_now_min.is_empty() {
        if let Ok(value) = env.test_now_min.parse::<u32>() {
            now_min = value;
        }
    }
    if !env.test_weekday.is_empty() {
        if let Ok(value) = env.test_weekday.parse::<u32>() {
            if (1..=7).contains(&value) {
                weekday = value;
            }
        }
    }
    (now_min, weekday, now_iso)
}

fn rule_active(rule: &Rule, now_min: u32, weekday: u32) -> bool {
    if !rule.enabled {
        return false;
    }
    let in_today = rule.days.contains(&weekday);
    let previous = if weekday <= 1 { 7 } else { weekday - 1 };
    let in_previous = rule.days.contains(&previous);
    if rule.start == rule.end {
        in_today
    } else if rule.start < rule.end {
        in_today && now_min >= rule.start && now_min < rule.end
    } else {
        (in_today && now_min >= rule.start) || (in_previous && now_min < rule.end)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transition {
    Start,
    End,
}

impl Transition {
    fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

/// Minutes from `now_min` to the nearest future start/end of an enabled rule.
///
/// Scans the next eight days so an event always exists when a rule has days.
/// `start == end` means "all day": its boundaries are midnights, not the
/// configured time. Overnight rules (`start > end`) end on the following day.
fn next_transition(rules: &[Rule], now_min: u32, weekday: u32) -> Option<(u32, Transition)> {
    let mut best: Option<(u32, Transition)> = None;
    let mut consider = |abs: u32, kind: Transition| {
        if abs <= now_min {
            return;
        }
        let delta = abs - now_min;
        if best.map_or(true, |(current, _)| delta < current) {
            best = Some((delta, kind));
        }
    };
    for rule in rules
        .iter()
        .filter(|rule| rule.enabled && !rule.days.is_empty())
    {
        for offset in 0..=7u32 {
            let day = ((weekday.saturating_sub(1) + offset) % 7) + 1;
            let previous_day = ((weekday.saturating_sub(1) + offset + 6) % 7) + 1;
            if rule.days.contains(&day) {
                let start = if rule.start == rule.end {
                    0
                } else {
                    rule.start
                };
                consider(offset * 1440 + start, Transition::Start);
                if rule.start < rule.end {
                    consider(offset * 1440 + rule.end, Transition::End);
                }
            }
            // An overnight or "all day" instance ends on the day after one of
            // its selected days, which may be today.
            if rule.start >= rule.end && rule.days.contains(&previous_day) {
                let end = if rule.start == rule.end { 0 } else { rule.end };
                consider(offset * 1440 + end, Transition::End);
            }
        }
    }
    best
}

fn merge_actions(scan: &mut Scan, dnd: u8, ringer: u8) {
    match dnd {
        1 => {
            if scan.desired_dnd == 0 {
                scan.desired_dnd = 1;
            }
        }
        2 => scan.desired_dnd = 2,
        3 if scan.desired_dnd != 2 => scan.desired_dnd = 3,
        _ => {}
    }
    match ringer {
        1 => scan.desired_ringer = 1,
        2 => {
            if scan.desired_ringer != 1 {
                scan.desired_ringer = 2;
            }
        }
        3 if scan.desired_ringer == 0 => scan.desired_ringer = 3,
        _ => {}
    }
}

fn scan(env: &Env) -> Scan {
    let (now_min, weekday, _) = load_time(env);
    let mut result = Scan {
        active_count: 0,
        desired_dnd: 0,
        desired_ringer: 0,
        rules_total: 0,
        rules_enabled: 0,
        now_min,
        weekday,
        lang: "ru".to_string(),
        restore: true,
        restore_mode: RestoreMode::Baseline,
        enabled: true,
        rules: Vec::new(),
    };
    let Some(text) = sys::read_to_string(&env.config) else {
        return result;
    };
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(value) = line.strip_prefix("enabled=") {
            match value {
                "0" => result.enabled = false,
                "1" => result.enabled = true,
                _ => {}
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("lang=") {
            if matches!(value, "ru" | "en") {
                result.lang = value.to_string();
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("restore=") {
            match value {
                "0" => result.restore = false,
                "1" => result.restore = true,
                _ => {}
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("restore_mode=") {
            if let Some(mode) = RestoreMode::parse(value) {
                result.restore_mode = mode;
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("rule=") {
            result.rules_total += 1;
            let Some(rule) = parse_rule(value) else {
                continue;
            };
            if rule.enabled {
                result.rules_enabled += 1;
            }
            if rule_active(&rule, now_min, weekday) {
                result.active_count += 1;
                merge_actions(&mut result, rule.dnd, rule.ringer);
            }
            result.rules.push(rule);
        }
    }
    result
}

fn is_enabled(env: &Env) -> bool {
    let mut enabled = true;
    if let Some(text) = sys::read_to_string(&env.config) {
        for raw in text.lines() {
            let line = raw.trim_end_matches('\r');
            if let Some(value) = line.strip_prefix("enabled=") {
                match value {
                    "0" => enabled = false,
                    "1" => enabled = true,
                    _ => {}
                }
            }
        }
    }
    enabled
}

#[derive(Clone, Default)]
struct State {
    active: bool,
    saved_dnd: String,
    saved_ringer: String,
    dnd_touched: bool,
    ringer_touched: bool,
    ringer_ignored: bool,
    dnd_ringer_fixed: bool,
}

fn load_state(env: &Env) -> State {
    let mut state = State::default();
    let Some(text) = sys::read_to_string(&env.state) else {
        return state;
    };
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "active" => state.active = value == "1",
            "saved_dnd" => state.saved_dnd = value.to_string(),
            "saved_ringer" => state.saved_ringer = value.to_string(),
            "dnd_touched" => state.dnd_touched = value == "1",
            "ringer_touched" => state.ringer_touched = value == "1",
            "ringer_ignored" => state.ringer_ignored = value == "1",
            "dnd_ringer_fixed" => state.dnd_ringer_fixed = value == "1",
            _ => {}
        }
    }
    state
}

fn state_text(state: &State) -> String {
    format!(
        "active={}\nsaved_dnd={}\nsaved_ringer={}\ndnd_touched={}\nringer_touched={}\nringer_ignored={}\ndnd_ringer_fixed={}\n",
        u8::from(state.active),
        state.saved_dnd,
        state.saved_ringer,
        u8::from(state.dnd_touched),
        u8::from(state.ringer_touched),
        u8::from(state.ringer_ignored),
        u8::from(state.dnd_ringer_fixed)
    )
}

fn write_state(env: &Env, state: &State) {
    env.init_dirs();
    let _ = sys::write_atomic(&env.state, state_text(state).as_bytes());
    sys::set_mode(&env.state, 0o600);
}

fn write_baseline(env: &Env, dnd: &str, ringer: &str) {
    env.init_dirs();
    let text = format!("saved_dnd={dnd}\nsaved_ringer={ringer}\n");
    let _ = sys::write_atomic(&env.baseline, text.as_bytes());
    sys::set_mode(&env.baseline, 0o600);
}

fn load_baseline(env: &Env) -> Option<(String, String)> {
    let text = sys::read_to_string(&env.baseline)?;
    let mut dnd = None;
    let mut ringer = None;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if let Some(value) = line.strip_prefix("saved_dnd=") {
            dnd = Some(value.to_string());
        } else if let Some(value) = line.strip_prefix("saved_ringer=") {
            ringer = Some(value.to_string());
        }
    }
    if dnd.is_none() && ringer.is_none() {
        None
    } else {
        Some((dnd.unwrap_or_default(), ringer.unwrap_or_default()))
    }
}

fn get_dnd(env: &Env) -> String {
    if !env.test_dnd.is_empty() {
        return env.test_dnd.clone();
    }
    let value = run_capture(&env.settings_bin, &["get", "global", "zen_mode"]);
    if matches!(value.as_str(), "0" | "1" | "2" | "3") {
        value
    } else {
        String::new()
    }
}

fn ringer_cache_read(env: &Env) -> Option<String> {
    let text = sys::read_to_string(&env.ringer_cache)?;
    let mut parts = text.split_whitespace();
    let stamp: u64 = parts.next()?.parse().ok()?;
    let value = parts.next()?.to_string();
    if !matches!(value.as_str(), "0" | "1" | "2") {
        return None;
    }
    let now = sys::unix_seconds();
    if now.saturating_sub(stamp) > 300 {
        return None;
    }
    Some(value)
}

fn ringer_cache_write(env: &Env, value: &str) {
    if matches!(value, "0" | "1" | "2") {
        env.init_dirs();
        let _ = sys::write_atomic(
            &env.ringer_cache,
            format!("{} {value}\n", sys::unix_seconds()).as_bytes(),
        );
    }
}

fn get_ringer_dumpsys(env: &Env) -> String {
    let dump = run_capture(&env.dumpsys_bin, &["audio"]);
    let Some(line) = dump
        .lines()
        .find(|line| line.to_lowercase().contains("ringer mode"))
    else {
        return String::new();
    };
    let upper = line.to_uppercase();
    if upper.contains("SILENT") {
        "0".to_string()
    } else if upper.contains("VIBRATE") {
        "1".to_string()
    } else if upper.contains("NORMAL") {
        "2".to_string()
    } else if line.contains(": 0") || line.contains("=0") || line.contains("= 0") {
        "0".to_string()
    } else if line.contains(": 1") || line.contains("=1") || line.contains("= 1") {
        "1".to_string()
    } else if line.contains(": 2") || line.contains("=2") || line.contains("= 2") {
        "2".to_string()
    } else {
        String::new()
    }
}

fn get_ringer_fast(env: &Env) -> String {
    let value = run_capture(&env.settings_bin, &["get", "global", "mode_ringer"]);
    if matches!(value.as_str(), "0" | "1" | "2") {
        return value;
    }
    let value = run_capture(&env.settings_bin, &["get", "system", "mode_ringer"]);
    if matches!(value.as_str(), "0" | "1" | "2") {
        return value;
    }
    String::new()
}

fn get_ringer(env: &Env) -> String {
    if !env.test_ringer.is_empty() {
        return env.test_ringer.clone();
    }
    let value = get_ringer_dumpsys(env);
    if !value.is_empty() {
        ringer_cache_write(env, &value);
        return value;
    }
    let value = get_ringer_fast(env);
    if !value.is_empty() {
        ringer_cache_write(env, &value);
        return value;
    }
    ringer_cache_read(env).unwrap_or_default()
}

fn dnd_to_filter(dnd: u8) -> u8 {
    dnd + 1
}

fn notification_tx_code(api: u32) -> &'static str {
    match api {
        26 | 27 => "49",
        28 => "58",
        29 => "70",
        30 => "84",
        31 | 32 => "86",
        33 | 34 => "88",
        35 => "90",
        36 => "94",
        _ => "",
    }
}

fn ringer_tx_code(api: u32) -> &'static str {
    match api {
        24..=27 => "14",
        28 => "18",

        29 => "27",
        30 => "32",
        31 | 32 => "33",
        33 => "35",
        34 | 35 => "42",
        36 => "49",
        _ => "",
    }
}

fn append_cmd_log(env: &Env, line: &str) {
    let _ = sys::append_line(&env.cmd_log, line);
}

fn apply_dnd(env: &Env, dnd: u8, assignments: &mut Vec<String>) -> bool {
    if dnd > 3 {
        return false;
    }
    if env.dry_run {
        append_cmd_log(env, &format!("dnd={dnd}"));
        assignments.push(format!("NSS_TEST_DND={dnd}"));
        return true;
    }
    let mode = match dnd {
        0 => "off",
        1 => "priority",
        2 => "none",
        _ => "alarms",
    };
    if api(env) >= 30
        && sys::command_exists(&env.cmd_bin)
        && succeeds(&env.cmd_bin, &["notification", "set_dnd", mode])
    {
        for _ in 0..5 {
            if get_dnd(env) == dnd.to_string() {
                log(env, &format!("DND -> {mode} (cmd notification)"));
                return true;
            }
            thread::sleep(Duration::from_millis(200));
        }
        log(
            env,
            "WARN: cmd notification returned success but DND differs; trying settings",
        );
    }
    let code = notification_tx_code(api(env));
    if !code.is_empty() && sys::command_exists(&env.service_bin) {
        let filter = dnd_to_filter(dnd).to_string();
        let output = run_capture(
            &env.service_bin,
            &[
                "call",
                "notification",
                code,
                "s16",
                "android",
                "i32",
                &filter,
            ],
        );
        let lower = output.to_lowercase();
        if !lower.contains("error")
            && !lower.contains("exception")
            && !output.contains("does not exist")
        {
            for _ in 0..5 {
                if get_dnd(env) == dnd.to_string() {
                    log(env, &format!("DND -> {dnd} (service call)"));
                    return true;
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
    let dnd_text = dnd.to_string();
    if succeeds(
        &env.settings_bin,
        &["put", "global", "zen_mode", dnd_text.as_str()],
    ) {
        if get_dnd(env) == dnd_text {
            log(env, &format!("DND -> {dnd} (settings)"));
        } else {
            log(env, &format!("DND -> {dnd} (settings, unverified)"));
        }
        return true;
    }
    log(env, &format!("ERROR: could not set DND to {dnd}"));
    false
}

fn apply_ringer(env: &Env, raw: u8, assignments: &mut Vec<String>) -> bool {
    let mode = match raw {
        0 => "SILENT",
        1 => "VIBRATE",
        2 => "NORMAL",
        _ => return false,
    };
    if env.dry_run {
        append_cmd_log(env, &format!("ringer={raw}"));
        assignments.push(format!("NSS_TEST_RINGER={raw}"));
        return true;
    }
    if sys::command_exists(&env.cmd_bin)
        && succeeds(&env.cmd_bin, &["audio", "set-ringer-mode", mode])
    {
        let current = get_ringer(env);
        if current.is_empty() || current == raw.to_string() {
            ringer_cache_write(env, &raw.to_string());
            log(env, &format!("ringer -> {mode} (cmd audio)"));
            return true;
        }
        for _ in 0..5 {
            thread::sleep(Duration::from_millis(200));
            let current = get_ringer(env);
            if current.is_empty() || current == raw.to_string() {
                log(env, &format!("ringer -> {mode} (cmd audio)"));
                return true;
            }
        }
        log(
            env,
            "WARN: cmd audio returned success but ringer differs; trying service call",
        );
    }
    let raw_text = raw.to_string();
    let code = ringer_tx_code(api(env));
    if !code.is_empty() && sys::command_exists(&env.service_bin) {
        let output = run_capture(
            &env.service_bin,
            &[
                "call",
                "audio",
                code,
                "i32",
                raw_text.as_str(),
                "s16",
                "notifications_scheduler",
            ],
        );
        let lower = output.to_lowercase();
        if !lower.contains("error")
            && !lower.contains("exception")
            && !output.contains("does not exist")
        {
            let current = get_ringer(env);
            if current == raw.to_string() {
                log(env, &format!("ringer -> {mode} (service call)"));
            } else {
                log(env, &format!("ringer -> {mode} (service call, unverified)"));
            }
            ringer_cache_write(env, &raw.to_string());
            return true;
        }
    }
    if succeeds(
        &env.settings_bin,
        &["put", "global", "mode_ringer", raw_text.as_str()],
    ) {
        ringer_cache_write(env, &raw.to_string());
        log(
            env,
            &format!("WARN: ringer fallback used settings only ({mode})"),
        );
        return true;
    }
    log(env, &format!("ERROR: could not set ringer to {mode}"));
    false
}

fn save_state(env: &Env, scan: &Scan) {
    let (current_dnd, current_ringer) = match load_baseline(env) {
        Some((dnd, ringer)) => (dnd, ringer),
        None => {
            let dnd = get_dnd(env);
            let ringer = get_ringer(env);
            write_baseline(env, &dnd, &ringer);
            (dnd, ringer)
        }
    };
    let state = State {
        active: true,
        saved_dnd: current_dnd.clone(),
        saved_ringer: current_ringer.clone(),
        ..State::default()
    };
    write_state(env, &state);
    let _ = scan;
    log(
        env,
        &format!(
            "schedule active; baseline dnd={} ringer={}",
            if current_dnd.is_empty() {
                "?"
            } else {
                &current_dnd
            },
            if current_ringer.is_empty() {
                "?"
            } else {
                &current_ringer
            }
        ),
    );
}

fn sync_dnd(
    env: &Env,
    scan: &Scan,
    desired: u8,
    state: &mut State,
    assignments: &mut Vec<String>,
) -> bool {
    let target = if desired != 0 {
        desired.to_string()
    } else if state.dnd_touched {
        if scan.restore {
            if state.saved_dnd.is_empty() {
                return true;
            }
            state.saved_dnd.clone()
        } else {
            "0".to_string()
        }
    } else {
        return true;
    };
    let current = get_dnd(env);
    let mut ok = true;
    if current != target {
        if desired != 0 && state.dnd_touched {
            log(
                env,
                &format!(
                    "DND changed externally (cur={} target={target}); re-applying",
                    if current.is_empty() { "?" } else { &current }
                ),
            );
        }
        let value = target.parse::<u8>().unwrap_or(0);
        ok = apply_dnd(env, value, assignments);
        if ok && desired != 0 {
            state.dnd_touched = true;
            write_state(env, state);
        }
    } else if desired != 0 && !state.saved_dnd.is_empty() && state.saved_dnd != target {
        state.dnd_touched = true;
        write_state(env, state);
    }
    ok
}

fn sync_dnd_off(env: &Env, state: &mut State, assignments: &mut Vec<String>) {
    let current = get_dnd(env);
    if current != "0" {
        if apply_dnd(env, 0, assignments) {
            state.dnd_touched = true;
            write_state(env, state);
        }
    } else if !state.saved_dnd.is_empty() && state.saved_dnd != "0" {
        state.dnd_touched = true;
        write_state(env, state);
    }
}

fn sync_ringer(
    env: &Env,
    scan: &Scan,
    desired: u8,
    state: &mut State,
    assignments: &mut Vec<String>,
) -> bool {
    let target = if desired != 0 {
        match desired {
            1 => "0",
            2 => "1",
            3 => "2",
            _ => return true,
        }
        .to_string()
    } else if state.ringer_touched {
        if scan.restore {
            if state.saved_ringer.is_empty() {
                return true;
            }
            state.saved_ringer.clone()
        } else {
            "2".to_string()
        }
    } else {
        return true;
    };
    let current = get_ringer(env);
    let mut ok = true;
    if current != target {
        if desired != 0 && state.ringer_touched {
            log(
                env,
                &format!(
                    "ringer changed externally (cur={} target={target}); re-applying",
                    if current.is_empty() { "?" } else { &current }
                ),
            );
        }
        let value = target.parse::<u8>().unwrap_or(2);
        ok = apply_ringer(env, value, assignments);
        if ok && desired != 0 {
            state.ringer_touched = true;
            write_state(env, state);
        }
    } else if desired != 0 && !state.saved_ringer.is_empty() && state.saved_ringer != target {
        state.ringer_touched = true;
        write_state(env, state);
    }
    ok
}

fn restore_fixed_target(
    env: &Env,
    scan: &Scan,
    state: &mut State,
    assignments: &mut Vec<String>,
) -> Option<bool> {
    let (dnd, ringer) = scan.restore_mode.pair()?;
    let ok = if dnd > 0 {
        sync_dnd(env, scan, dnd, state, assignments)
    } else if ringer > 0 {
        // Ringer targets are full modes: like an active ringer rule, they
        // leave DND off instead of keeping the rule's DND.
        sync_dnd_off(env, state, assignments);
        sync_ringer(env, scan, ringer, state, assignments)
    } else {
        true
    };
    Some(ok)
}

fn restore_state(env: &Env, scan: &Scan, state: &mut State, assignments: &mut Vec<String>) -> bool {
    if !state.active {
        return true;
    }
    if scan.restore {
        if let Some(ok) = restore_fixed_target(env, scan, state, assignments) {
            if !ok {
                log(env, "restore failed; will retry");
                return false;
            }
            let _ = fs::remove_file(&env.state);
            let _ = fs::remove_file(&env.baseline);
            state.active = false;
            log(
                env,
                &format!(
                    "restored (restore_mode={} touched dnd={} ringer={})",
                    scan.restore_mode.as_str(),
                    u8::from(state.dnd_touched),
                    u8::from(state.ringer_touched)
                ),
            );
            return true;
        }
    }
    let ringer_target = if scan.restore && !state.saved_ringer.is_empty() {
        state.saved_ringer.clone()
    } else {
        "2".to_string()
    };
    let dnd_target = if scan.restore && !state.saved_dnd.is_empty() {
        state.saved_dnd.clone()
    } else {
        "0".to_string()
    };
    let mut failed = false;
    if state.ringer_touched && !apply_ringer(env, ringer_target.parse().unwrap_or(2), assignments) {
        failed = true;
    }
    if state.dnd_touched && !apply_dnd(env, dnd_target.parse().unwrap_or(0), assignments) {
        failed = true;
    }
    if failed {
        log(env, "restore failed; will retry");
        return false;
    }
    let _ = fs::remove_file(&env.state);
    let _ = fs::remove_file(&env.baseline);
    state.active = false;
    log(
        env,
        &format!(
            "restored (restore={} touched dnd={} ringer={} saved_dnd={} saved_ringer={})",
            u8::from(scan.restore),
            u8::from(state.dnd_touched),
            u8::from(state.ringer_touched),
            if state.saved_dnd.is_empty() {
                "?"
            } else {
                &state.saved_dnd
            },
            if state.saved_ringer.is_empty() {
                "?"
            } else {
                &state.saved_ringer
            }
        ),
    );
    true
}

fn recover_baseline(env: &Env, scan: &Scan, assignments: &mut Vec<String>) -> bool {
    let Some((base_dnd, base_ringer)) = load_baseline(env) else {
        let _ = fs::remove_file(&env.baseline);
        return true;
    };
    if scan.restore {
        let mut state = State::default();
        if let Some(ok) = restore_fixed_target(env, scan, &mut state, assignments) {
            if !ok {
                log(env, "baseline recovery failed; will retry");
                return false;
            }
            let _ = fs::remove_file(&env.baseline);
            let _ = fs::remove_file(&env.state);
            log(
                env,
                &format!(
                    "recovered restore target after state loss (restore_mode={})",
                    scan.restore_mode.as_str()
                ),
            );
            return true;
        }
    }
    let mut failed = false;
    if scan.restore {
        let ringer = if base_ringer.is_empty() {
            "2"
        } else {
            &base_ringer
        };
        if !apply_ringer(env, ringer.parse().unwrap_or(2), assignments) {
            failed = true;
        }
        let dnd = if base_dnd.is_empty() { "0" } else { &base_dnd };
        if !apply_dnd(env, dnd.parse().unwrap_or(0), assignments) {
            failed = true;
        }
    } else {
        if !apply_dnd(env, 0, assignments) {
            failed = true;
        }
        if !apply_ringer(env, 2, assignments) {
            failed = true;
        }
    }
    if failed {
        log(env, "baseline recovery failed; will retry");
        return false;
    }
    let _ = fs::remove_file(&env.baseline);
    log(
        env,
        &format!(
            "recovered baseline after state loss (dnd={} ringer={})",
            if base_dnd.is_empty() { "?" } else { &base_dnd },
            if base_ringer.is_empty() {
                "?"
            } else {
                &base_ringer
            }
        ),
    );
    true
}

/// Serializes mutating runs with an advisory `flock(2)` file lock. The kernel
/// releases it when the holder exits, so there is no stale-pid bookkeeping.
fn acquire_lock(env: &Env) -> Option<sys::FileLock> {
    env.init_dirs();
    let legacy = env.data_dir.join("lock");
    if legacy.is_dir() {
        // Leftover `mkdir` lock from a previous module version. It is never
        // trusted or recreated; the flock below is authoritative.
        let _ = fs::remove_dir_all(&legacy);
    }
    let tries = sys::env_string("NSS_LOCK_TRIES", "25")
        .parse::<u32>()
        .unwrap_or(25)
        .max(1);
    sys::FileLock::acquire(&env.lock, tries).ok()
}

fn tick(env: &Env) -> (i32, Vec<String>, Option<Scan>) {
    let Some(_lock) = acquire_lock(env) else {
        eprintln!("busy: another notifications operation is running");
        return (3, Vec::new(), None);
    };
    let scan = scan(env);
    let mut assignments = Vec::new();
    if !scan.enabled {
        let mut state = load_state(env);
        if state.active {
            let _ = restore_state(env, &scan, &mut state, &mut assignments);
        } else if env.baseline.exists() {
            let _ = recover_baseline(env, &scan, &mut assignments);
        }
        return (0, assignments, Some(scan));
    }
    let mut state = load_state(env);
    if scan.active_count > 0 && (scan.desired_dnd != 0 || scan.desired_ringer != 0) {
        if !state.active {
            save_state(env, &scan);
            state = load_state(env);
        }
        if scan.desired_dnd != 0 {
            if !state.dnd_ringer_fixed {
                if state.ringer_touched {
                    sync_ringer(env, &scan, 0, &mut state, &mut assignments);
                }
                state.dnd_ringer_fixed = true;
                write_state(env, &state);
            }
            if scan.desired_ringer != 0 && !state.ringer_ignored {
                log(
                    env,
                    &format!(
                        "DND={} controls the ringer; ringer action ignored",
                        scan.desired_dnd
                    ),
                );
                state.ringer_ignored = true;
                write_state(env, &state);
            }
            sync_dnd(env, &scan, scan.desired_dnd, &mut state, &mut assignments);
            state.ringer_touched = true;
            write_state(env, &state);
        } else if scan.desired_ringer != 0 {
            sync_dnd_off(env, &mut state, &mut assignments);
            sync_ringer(
                env,
                &scan,
                scan.desired_ringer,
                &mut state,
                &mut assignments,
            );
        } else {
            sync_dnd(env, &scan, 0, &mut state, &mut assignments);
            sync_ringer(env, &scan, 0, &mut state, &mut assignments);
        }
    } else if state.active {
        let _ = restore_state(env, &scan, &mut state, &mut assignments);
    } else if env.baseline.exists() {
        let _ = recover_baseline(env, &scan, &mut assignments);
    }
    (0, assignments, Some(scan))
}

fn restore_all(env: &Env) -> (i32, Vec<String>) {
    let Some(_lock) = acquire_lock(env) else {
        eprintln!("busy: another notifications operation is running");
        return (3, Vec::new());
    };
    let scan = scan(env);
    let mut state = load_state(env);
    let mut assignments = Vec::new();
    let ok = if state.active {
        restore_state(env, &scan, &mut state, &mut assignments)
    } else {
        recover_baseline(env, &scan, &mut assignments)
    };
    (if ok { 0 } else { 1 }, assignments)
}

fn pid_matches(pid: &str, needle: &str) -> bool {
    let path = PathBuf::from(format!("/proc/{pid}/cmdline"));
    sys::read_cmdline(&path)
        .map(|parts| parts.join(" ").contains(needle))
        .unwrap_or(false)
}

fn supervisor_alive(env: &Env) -> bool {
    sys::read_trim(&env.supervisor_pid())
        .map(|pid| pid_matches(&pid, "notif-supervisor"))
        .unwrap_or(false)
}

/// Wakes a running scheduler so a fresh command is applied immediately instead
/// of waiting for the next minute (or the idle sleep). Best-effort: a missing
/// or dead daemon is not an error. `wait` polls briefly for a pid file that the
/// just-started supervisor has not written yet.
fn wake_daemon(env: &Env, wait: bool) {
    let mut attempts = if wait { 20 } else { 1 };
    loop {
        if let Some(pid) = sys::read_trim(&env.daemon_pid()) {
            if pid_matches(&pid, "notif-scheduler") {
                if let Ok(number) = pid.parse::<i32>() {
                    // SAFETY: SIGUSR1 to a process identified by cmdline; the
                    // handler only sets an atomic.
                    unsafe {
                        libc::kill(number, libc::SIGUSR1);
                    }
                }
                return;
            }
        }
        attempts -= 1;
        if attempts <= 0 {
            return;
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn status(env: &Env) {
    let enabled = is_enabled(env);
    let scan = scan(env);
    let state = load_state(env);
    let active =
        enabled && scan.active_count > 0 && (scan.desired_dnd != 0 || scan.desired_ringer != 0);
    let old_module = env.old_module_dir.is_dir()
        && !env.old_module_dir.join("remove").exists()
        && !env.old_module_dir.join("disable").exists();
    println!("enabled={}", u8::from(enabled));
    println!("version={}", sys::module_version());
    println!("api={}", api(env));
    println!("lang={}", scan.lang);
    println!("restore={}", u8::from(scan.restore));
    println!("restore_mode={}", scan.restore_mode.as_str());
    let (_, _, now_iso) = load_time(env);
    println!("now={now_iso}");
    println!("weekday={}", scan.weekday);
    println!("now_min={}", scan.now_min);
    println!("active={}", u8::from(active));
    println!("active_rules={}", scan.active_count);
    println!("rules_total={}", scan.rules_total);
    println!("rules_enabled={}", scan.rules_enabled);
    println!("dnd={}", get_dnd(env));
    println!("ringer={}", get_ringer(env));
    println!("state_active={}", u8::from(state.active));
    println!("saved_dnd={}", state.saved_dnd);
    println!("saved_ringer={}", state.saved_ringer);
    println!("desired_dnd={}", scan.desired_dnd);
    println!("desired_ringer={}", scan.desired_ringer);
    match next_transition(&scan.rules, scan.now_min, scan.weekday) {
        Some((delta, kind)) => {
            let next = (scan.now_min + delta) % 1440;
            println!("next_change_min={delta}");
            println!("next_at={:02}:{:02}", next / 60, next % 60);
            println!("next_kind={}", kind.as_str());
        }
        None => {
            println!("next_change_min=");
            println!("next_at=");
            println!("next_kind=none");
        }
    }
    println!("dnd_touched={}", u8::from(state.dnd_touched));
    println!("ringer_touched={}", u8::from(state.ringer_touched));
    println!("old_module={}", u8::from(old_module));
    println!(
        "supervisor={}",
        if supervisor_alive(env) {
            "alive"
        } else {
            "dead"
        }
    );
    println!("baseline={}", u8::from(env.baseline.exists()));
}

fn config_set(env: &Env, key: &str, value: &str) {
    env.init_dirs();
    let mut config = crate::config::Config::load(&env.config);
    config.ensure_with_header("# modules_magisk notifications v1");
    config.set(key, value);
    let _ = config.save();
    sys::set_mode(&env.config, 0o600);
}

fn start_daemon(env: &Env) -> bool {
    env.init_dirs();
    let Ok(log_file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&env.log)
    else {
        return false;
    };
    let Ok(err_file) = log_file.try_clone() else {
        return false;
    };
    let mut command = match std::env::var_os("NSS_SUPERVISOR_BIN") {
        Some(value) if !value.is_empty() => std::process::Command::new(value),
        _ => {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            let mut command = std::process::Command::new(exe);
            command.arg("notif-supervisor");
            command
        }
    };
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log_file))
        .stderr(std::process::Stdio::from(err_file));
    // SAFETY: pre_exec runs after fork and before exec; setsid is
    // async-signal-safe. Detaching keeps the daemon alive when the
    // KsuWebUI session sends SIGHUP to its process group.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn().is_ok()
}

fn stop_daemon(env: &Env) {
    for (path, needle) in [
        (env.supervisor_pid(), "notif-supervisor"),
        (env.daemon_pid(), "notif-scheduler"),
    ] {
        if let Some(pid) = sys::read_trim(&path) {
            if let Ok(number) = pid.parse::<i32>() {
                if pid_matches(&pid, needle) {
                    // SAFETY: SIGTERM to a process we identified by cmdline.
                    unsafe {
                        libc::kill(number, libc::SIGTERM);
                    }
                }
            }
        }
        let _ = fs::remove_file(path);
    }
}

fn set_enabled(env: &Env, enabled: bool) -> Result<i32> {
    config_set(env, "enabled", if enabled { "1" } else { "0" });
    if enabled {
        let _ = tick(env);
        // Idempotent: a failed disable keeps the daemon for retry, so a
        // repeated enable must replace it instead of spawning a second one.
        stop_daemon(env);
        if !start_daemon(env) {
            log(env, "enable: failed to start daemon");
            return Ok(1);
        }
        return Ok(0);
    }
    let (code, _) = restore_all(env);
    if code != 0 {
        log(env, "disable: restore failed; keeping daemon for retry");
        return Ok(1);
    }
    stop_daemon(env);
    Ok(0)
}

fn print_assignments(assignments: &[String]) {
    for assignment in assignments {
        println!("{assignment}");
    }
}

fn hidden_scan(env: &Env) -> Result<i32> {
    let scan = scan(env);
    println!("active_count={}", scan.active_count);
    println!("desired_dnd={}", scan.desired_dnd);
    println!("desired_ringer={}", scan.desired_ringer);
    println!("rules_total={}", scan.rules_total);
    println!("rules_enabled={}", scan.rules_enabled);
    println!("now_min={}", scan.now_min);
    println!("weekday={}", scan.weekday);
    println!("lang={}", scan.lang);
    println!("restore={}", u8::from(scan.restore));
    Ok(0)
}

fn hidden_tick(env: &Env) -> Result<i32> {
    let (code, assignments, _) = tick(env);
    print_assignments(&assignments);
    Ok(code)
}

fn hidden_restore_all(env: &Env) -> Result<i32> {
    let (code, assignments) = restore_all(env);
    print_assignments(&assignments);
    Ok(code)
}

fn hidden_apply_dnd(env: &Env, value: &str) -> Result<i32> {
    let dnd = value.parse::<u8>().unwrap_or(0);
    let mut assignments = Vec::new();
    let ok = apply_dnd(env, dnd, &mut assignments);
    print_assignments(&assignments);
    Ok(if ok { 0 } else { 1 })
}

fn hidden_apply_ringer(env: &Env, value: &str) -> Result<i32> {
    let ringer = value.parse::<u8>().unwrap_or(2);
    let mut assignments = Vec::new();
    let ok = apply_ringer(env, ringer, &mut assignments);
    print_assignments(&assignments);
    Ok(if ok { 0 } else { 1 })
}

fn sleep_to_next_minute() {
    let second = sys::local_time().map(|time| time.second).unwrap_or(0);
    let wait = if second >= 60 { 20 } else { 60 - second };
    thread::sleep(Duration::from_secs(wait.max(1) as u64));
}

static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn stop_handler(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

extern "C" fn wake_handler(_: libc::c_int) {
    WAKE.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn install_stop_handler() {
    // SAFETY: both handlers only store into atomics.
    unsafe {
        libc::signal(libc::SIGTERM, stop_handler as *const () as usize);
        libc::signal(libc::SIGINT, stop_handler as *const () as usize);
        libc::signal(libc::SIGHUP, stop_handler as *const () as usize);
        libc::signal(libc::SIGUSR1, wake_handler as *const () as usize);
    }
}

/// Sleeps up to `seconds` in a single `nanosleep` call.
///
/// `nanosleep` is never restarted after a signal, so any signal (SIGTERM to
/// stop, SIGUSR1 from `notif-ctl`) returns early and the caller re-evaluates
/// the schedule. `std::thread::sleep` would transparently resume on EINTR and
/// defeat that. The 900 s cap in the caller bounds clock/DST jumps.
fn sleep_seconds(seconds: u32) {
    let request = libc::timespec {
        tv_sec: seconds as libc::time_t,
        tv_nsec: 0,
    };
    // SAFETY: `request` is a valid timespec and nanosleep does not keep the
    // pointer after returning.
    let _ = unsafe { libc::nanosleep(&request, std::ptr::null_mut()) };
}

fn idle_wait_seconds(scan: &Scan) -> u32 {
    if !scan.enabled {
        return 900;
    }
    match next_transition(&scan.rules, scan.now_min, scan.weekday) {
        Some((delta, _)) => delta.clamp(1, 900),
        None => 900,
    }
}

pub fn run_scheduler() -> Result<i32> {
    let env = Env::new();
    env.init_dirs();
    install_stop_handler();
    let pid = std::process::id();
    let _ = sys::write_atomic(&env.daemon_pid(), format!("{pid}\n").as_bytes());
    let _ = sys::write_file(Path::new("/proc/self/oom_score_adj"), b"-1000\n");
    log(
        &env,
        &format!("scheduler started (pid {pid}, api {})", api(&env)),
    );
    if sys::command_exists(&env.getprop_bin) {
        let mut attempts = 0;
        while run_capture(&env.getprop_bin, &["sys.boot_completed"]) != "1" {
            attempts += 1;
            if attempts >= 180 {
                break;
            }
            thread::sleep(Duration::from_secs(2));
        }
        thread::sleep(Duration::from_secs(5));
    }
    log(&env, "scheduler loop started (minute ticks)");
    let mut idle = false;
    while !STOP.load(std::sync::atomic::Ordering::SeqCst) {
        let woken = WAKE.swap(false, std::sync::atomic::Ordering::SeqCst);
        if woken && idle {
            log(&env, "woken by signal");
        }
        let (_, _, scan) = tick(&env);
        let state = load_state(&env);
        let now_idle = match &scan {
            Some(scan) => {
                !scan.enabled || (scan.active_count == 0 && !state.active && !env.baseline.exists())
            }
            // A busy tick means another command is working: keep the
            // watchdog cadence.
            None => false,
        };
        if now_idle {
            let wait = scan.as_ref().map(idle_wait_seconds).unwrap_or(900);
            if !idle {
                log(&env, &format!("idle sleep {wait}s"));
                idle = true;
            }
            sleep_seconds(wait);
        } else {
            if idle {
                log(&env, "schedule active; minute ticks");
                idle = false;
            }
            sleep_to_next_minute();
        }
    }
    let _ = fs::remove_file(env.daemon_pid());
    log(&env, "scheduler stopped");
    Ok(0)
}

pub fn run_supervisor() -> Result<i32> {
    let env = Env::new();
    env.init_dirs();
    install_stop_handler();
    let pid = std::process::id();
    let _ = sys::write_atomic(&env.supervisor_pid(), format!("{pid}\n").as_bytes());
    let mut backoff = 5u64;
    while !STOP.load(std::sync::atomic::Ordering::SeqCst) {
        let started = sys::unix_seconds();
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("mmctl"));
        let mut child = std::process::Command::new(exe);
        child
            .arg("notif-scheduler")
            .stdin(std::process::Stdio::null());
        if let Ok(file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&env.log)
        {
            if let Ok(err) = file.try_clone() {
                child.stdout(std::process::Stdio::from(file));
                child.stderr(std::process::Stdio::from(err));
            }
        }
        let _ = child.status();
        let ended = sys::unix_seconds();
        if ended.saturating_sub(started) >= 60 {
            backoff = 5;
        } else {
            backoff = (backoff * 2).min(300);
        }
        if STOP.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        thread::sleep(Duration::from_secs(backoff));
    }
    let _ = fs::remove_file(env.supervisor_pid());
    Ok(0)
}

pub fn run_ctl(args: &[String]) -> Result<i32> {
    let env = Env::new();
    let command = args.first().map(String::as_str).unwrap_or("tick");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    match command {
        "tick" | "_tick" => {
            let code = hidden_tick(&env);
            wake_daemon(&env, false);
            code
        }
        "status" | "_status" => {
            status(&env);
            Ok(0)
        }
        "restore" | "_restore-all" => {
            let code = hidden_restore_all(&env);
            wake_daemon(&env, false);
            code
        }
        "enable" => {
            let code = set_enabled(&env, true);
            wake_daemon(&env, true);
            code
        }
        "disable" => {
            let code = set_enabled(&env, false);
            wake_daemon(&env, false);
            code
        }
        "set-enabled" => match rest.first().map(String::as_str).unwrap_or("") {
            "1" => {
                let code = set_enabled(&env, true);
                wake_daemon(&env, true);
                code
            }
            "0" => {
                let code = set_enabled(&env, false);
                wake_daemon(&env, false);
                code
            }
            _ => {
                eprintln!("usage: ctl.sh tick|status|restore|enable|disable|log|version");
                Ok(2)
            }
        },
        "log" => {
            let count = rest
                .first()
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(200);
            print!("{}", sys::tail_lines(&env.log, count));
            Ok(0)
        }
        "version" => {
            println!("{}", sys::module_version());
            Ok(0)
        }
        "_scan" => hidden_scan(&env),
        "_apply-dnd" => hidden_apply_dnd(&env, rest.first().map(String::as_str).unwrap_or("0")),
        "_apply-ringer" => {
            hidden_apply_ringer(&env, rest.first().map(String::as_str).unwrap_or("2"))
        }
        "_is-enabled" => {
            println!("{}", u8::from(is_enabled(&env)));
            Ok(0)
        }
        "-h" | "--help" | "help" => {
            println!("{CTL_USAGE}");
            Ok(0)
        }
        _ => {
            eprintln!("usage: ctl.sh tick|status|restore|enable|disable|log|version");
            Ok(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_scan() -> Scan {
        Scan {
            active_count: 0,
            desired_dnd: 0,
            desired_ringer: 0,
            rules_total: 0,
            rules_enabled: 0,
            now_min: 0,
            weekday: 1,
            lang: "ru".to_string(),
            restore: true,
            restore_mode: RestoreMode::Baseline,
            enabled: true,
            rules: Vec::new(),
        }
    }

    fn rule(days: &[u32], start: u32, end: u32, enabled: bool) -> Rule {
        Rule {
            enabled,
            days: days.to_vec(),
            start,
            end,
            dnd: 2,
            ringer: 0,
        }
    }

    #[test]
    fn next_transition_finds_the_nearest_boundary() {
        // Monday 10:00, rule 09:00-17:00 on Monday: the end is next.
        let rules = vec![rule(&[1], 540, 1020, true)];
        assert_eq!(
            next_transition(&rules, 600, 1),
            Some((420, Transition::End))
        );
        // Before the start the start comes first.
        assert_eq!(
            next_transition(&rules, 300, 1),
            Some((240, Transition::Start))
        );
        // Tuesday: the next Monday start is a week away.
        assert_eq!(
            next_transition(&rules, 600, 2),
            Some((6 * 1440 + 540 - 600, Transition::Start))
        );
    }

    #[test]
    fn next_transition_handles_midnight_and_overnight_rules() {
        // 23:00-07:00 on Monday, now Monday 22:00: start in an hour.
        let overnight = vec![rule(&[1], 1380, 420, true)];
        assert_eq!(
            next_transition(&overnight, 1320, 1),
            Some((60, Transition::Start))
        );
        // Monday 23:30: the end is 07:00 on Tuesday.
        assert_eq!(
            next_transition(&overnight, 1410, 1),
            Some((450, Transition::End))
        );
        // Tuesday 06:00: the end is still today (started on Monday).
        assert_eq!(
            next_transition(&overnight, 360, 2),
            Some((60, Transition::End))
        );
        // "All day" (start == end) flips at midnight.
        let all_day = vec![rule(&[1], 540, 540, true)];
        assert_eq!(
            next_transition(&all_day, 600, 1),
            Some((840, Transition::End))
        );
        assert_eq!(
            next_transition(&all_day, 1439, 1),
            Some((1, Transition::End))
        );
        assert_eq!(
            next_transition(&all_day, 10, 2),
            Some((6 * 1440 - 10, Transition::Start))
        );
    }

    #[test]
    fn next_transition_skips_disabled_and_empty_rules() {
        assert_eq!(next_transition(&[], 600, 1), None);
        let disabled = vec![rule(&[1], 540, 1020, false)];
        assert_eq!(next_transition(&disabled, 600, 1), None);
        let no_days = vec![rule(&[], 540, 1020, true)];
        assert_eq!(next_transition(&no_days, 600, 1), None);
    }

    #[test]
    fn next_transition_picks_the_earliest_of_several_rules() {
        let rules = vec![
            rule(&[1], 540, 1020, true),
            rule(&[1], 720, 780, true),
            rule(&[2], 480, 500, true),
        ];
        // Monday 10:00: 12:00 start of the second rule beats 17:00 end.
        assert_eq!(
            next_transition(&rules, 600, 1),
            Some((120, Transition::Start))
        );
        // Monday 12:30: the 13:00 end of the second rule is nearest.
        assert_eq!(next_transition(&rules, 750, 1), Some((30, Transition::End)));
    }

    #[test]
    fn parses_legacy_and_new_rules() {
        let legacy = parse_rule("1|1|09:00|17:00|6");
        assert!(legacy.is_some());
        if let Some(rule) = legacy {
            assert_eq!(rule.dnd, 2);
            assert_eq!(rule.ringer, 0);
        }
        // Removed presets: "sound" -> don't change, "alarms only" -> priority.
        assert_eq!(
            parse_rule("1|1|09:00|17:00|1").map(|rule| (rule.dnd, rule.ringer)),
            Some((0, 0))
        );
        assert_eq!(
            parse_rule("1|1|09:00|17:00|5").map(|rule| (rule.dnd, rule.ringer)),
            Some((1, 0))
        );
        let new = parse_rule("1|1,2|09:00|17:00|3|1");
        assert!(new.is_some());
        if let Some(rule) = new {
            assert_eq!(rule.dnd, 3);
            assert_eq!(rule.ringer, 1);
            assert_eq!(rule.days, vec![1, 2]);
        }
        assert!(parse_rule("1|1|25:00|17:00|2|1").is_none());
        assert!(parse_rule("1|1|09:00|17:00|9|1").is_none());
        assert!(parse_rule("1|1|09:00").is_none());
    }

    #[test]
    fn merges_actions_by_strength() {
        let mut scan = empty_scan();
        merge_actions(&mut scan, 1, 1);
        assert_eq!(scan.desired_dnd, 1);
        assert_eq!(scan.desired_ringer, 1);
        merge_actions(&mut scan, 2, 2);
        assert_eq!(scan.desired_dnd, 2);
        assert_eq!(scan.desired_ringer, 1);
        // "none" (2) is stronger than "alarms" (3), so dnd stays 2.
        merge_actions(&mut scan, 3, 3);
        assert_eq!(scan.desired_dnd, 2);
        assert_eq!(scan.desired_ringer, 1);

        let mut scan = empty_scan();
        merge_actions(&mut scan, 3, 0);
        merge_actions(&mut scan, 1, 0);
        assert_eq!(scan.desired_dnd, 3);
    }

    #[test]
    fn evaluates_normal_and_overnight_intervals() {
        let rule = Rule {
            enabled: true,
            days: vec![1],
            start: 540,
            end: 1020,
            dnd: 2,
            ringer: 0,
        };
        assert!(rule_active(&rule, 540, 1));
        assert!(rule_active(&rule, 1019, 1));
        assert!(!rule_active(&rule, 1020, 1));
        assert!(!rule_active(&rule, 539, 1));
        assert!(!rule_active(&rule, 600, 2));

        let overnight = Rule {
            enabled: true,
            days: vec![1],
            start: 1380,
            end: 420,
            dnd: 2,
            ringer: 0,
        };
        assert!(rule_active(&overnight, 1410, 1));
        assert!(rule_active(&overnight, 360, 2));
        assert!(!rule_active(&overnight, 480, 2));
        assert!(!rule_active(&overnight, 1320, 1));
    }

    #[test]
    fn maps_restore_modes_to_pairs() {
        assert_eq!(RestoreMode::Baseline.pair(), None);
        assert_eq!(RestoreMode::Sound.pair(), Some((0, 3)));
        assert_eq!(RestoreMode::Vibrate.pair(), Some((0, 2)));
        assert_eq!(RestoreMode::Silent.pair(), Some((0, 1)));
        assert_eq!(RestoreMode::Priority.pair(), Some((1, 0)));
        assert_eq!(RestoreMode::Total.pair(), Some((2, 0)));
        assert_eq!(
            RestoreMode::parse("silent").map(RestoreMode::as_str),
            Some("silent")
        );
        assert_eq!(
            RestoreMode::parse("sound").map(RestoreMode::as_str),
            Some("sound")
        );
        assert_eq!(RestoreMode::parse("bogus"), None);
    }
}
