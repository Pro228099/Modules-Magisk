//! `taskctl` — task manager and debloater.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
  restore-all          restore-debloat + autostart-enable for every backup
  autostart            self-start apps: P|package|boot|job|alarm|disabled|persistent|allow|protected
  autostart-disable <pkg> block background jobs/alarms + boot receivers
  autostart-disable-full <pkg> fully disable the app (pm disable-user)
  autostart-enable <pkg>  restore the saved appop/components
  icons                icon cache status
  version";

const PROTECTED_DEFAULT: &str =
    "android com.android.systemui com.android.phone com.android.bluetooth com.android.providers.settings com.android.server.telecom com.android.shell";

struct Env {
    proc_dir: PathBuf,
    uptime_file: PathBuf,
    meminfo_bin: String,
    ps_bin: String,
    am_bin: String,
    monkey_bin: String,
    kill_bin: String,
    pm_bin: String,
    cmd_bin: String,
    dumpsys_bin: String,
    icon_dir: PathBuf,
    appicons_dex: PathBuf,
    data_dir: PathBuf,
    debloat_bak: PathBuf,
    autostart_appop_bak: PathBuf,
    autostart_comp_bak: PathBuf,
    autostart_extra_bak: PathBuf,
    autostart_full_bak: PathBuf,
    hz: u64,
    protected: Vec<String>,
}

impl Env {
    fn new() -> Self {
        let module_dir = sys::module_dir();
        let cmd_bin = sys::env_string(
            "TASK_CMD_BIN",
            if sys::is_executable(Path::new("/system/bin/cmd")) {
                "/system/bin/cmd"
            } else {
                "cmd"
            },
        );
        let data_dir = sys::env_path("TASK_DATA_DIR", format!("{}/tasks", sys::DATA_ROOT));
        let protected = sys::env_string("TASK_PROTECTED", PROTECTED_DEFAULT)
            .split_whitespace()
            .map(ToOwned::to_owned)
            .collect();
        Self {
            proc_dir: sys::env_path("TASK_PROC_DIR", "/proc"),
            uptime_file: sys::env_path("TASK_UPTIME_FILE", "/proc/uptime"),
            meminfo_bin: sys::env_string("TASK_MEMINFO_BIN", "dumpsys"),
            ps_bin: sys::env_string("TASK_PS_BIN", "ps"),
            am_bin: sys::env_string("TASK_AM_BIN", "am"),
            monkey_bin: sys::env_string("TASK_MONKEY_BIN", "monkey"),
            kill_bin: sys::env_string("TASK_KILL_BIN", "kill"),
            pm_bin: sys::env_string("TASK_PM_BIN", "pm"),
            cmd_bin,
            dumpsys_bin: sys::env_string("TASK_DUMPSYS_BIN", "dumpsys"),
            icon_dir: sys::env_path("TASK_ICON_DIR", module_dir.join("webroot/icons")),
            appicons_dex: sys::env_path("TASK_APPICONS_DEX", module_dir.join("bin/appicons.dex")),
            debloat_bak: data_dir.join("debloat.bak"),
            autostart_appop_bak: data_dir.join("autostart.appops"),
            autostart_comp_bak: data_dir.join("autostart.components"),
            autostart_extra_bak: data_dir.join("autostart.extra"),
            autostart_full_bak: data_dir.join("autostart.full"),
            hz: sys::env_string("TASK_HZ", "100").parse().unwrap_or(100),
            protected,
            data_dir,
        }
    }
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

fn is_protected(env: &Env, pkg: &str) -> bool {
    env.protected.iter().any(|candidate| candidate == pkg)
}

fn pkg_of(name: &str) -> String {
    name.split(':').next().unwrap_or(name).to_string()
}

fn read_proc(env: &Env, pid: &str, name: &str) -> String {
    sys::read_trim(&env.proc_dir.join(pid).join(name)).unwrap_or_default()
}

fn uid_of(env: &Env, pid: &str) -> String {
    let status = read_proc(env, pid, "status");
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest.split_whitespace().next().unwrap_or("").to_string();
        }
    }
    String::new()
}

fn adj_of(env: &Env, pid: &str) -> String {
    read_proc(env, pid, "oom_score_adj")
}

fn page_size() -> u64 {
    // SAFETY: sysconf is a read-only libc query.
    let value = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if value > 0 {
        value as u64
    } else {
        4096
    }
}

fn rss_of(env: &Env, pid: &str) -> u64 {
    let statm = read_proc(env, pid, "statm");
    let Some(pages) = statm.split_whitespace().nth(1) else {
        return 0;
    };
    let Ok(pages) = pages.parse::<u64>() else {
        return 0;
    };
    pages.saturating_mul(page_size()) / 1024
}

fn uptime_of(env: &Env, pid: &str, boot: u64) -> u64 {
    if boot == 0 {
        return 0;
    }
    let stat = read_proc(env, pid, "stat");
    let Some(index) = stat.rfind(") ") else {
        return 0;
    };
    let fields: Vec<&str> = stat[index + 2..].split_whitespace().collect();
    let Some(start) = fields.get(19).and_then(|value| value.parse::<u64>().ok()) else {
        return 0;
    };
    if start == 0 {
        return 0;
    }
    boot.saturating_sub(start / env.hz)
}

fn state_of(kind: &str, adj: &str) -> String {
    match kind {
        "activities" => return "foreground".to_string(),
        "service" => return "service".to_string(),
        "system" | "persistent" => return "system".to_string(),
        _ => {}
    }
    let Ok(adj) = adj.parse::<i64>() else {
        return "unknown".to_string();
    };
    if adj <= -700 {
        "foreground".to_string()
    } else if adj < 0 {
        "service".to_string()
    } else if adj >= 900 {
        "cached".to_string()
    } else {
        "background".to_string()
    }
}

#[derive(Clone)]
struct Proc {
    pkg: String,
    pss: u64,
    pid: String,
    name: String,
    uid: String,
    adj: String,
    state: String,
    metric: String,
    rss: u64,
    uptime: u64,
}

struct RawProc {
    pss: u64,
    name: String,
    pid: String,
    kind: String,
}

fn extract_meminfo(env: &Env) -> Vec<RawProc> {
    let text = run_capture(&env.meminfo_bin, &["meminfo"]);
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with("Total PSS by process:") {
            inside = true;
            continue;
        }
        if inside && line.starts_with("Total PSS by ") {
            inside = false;
        }
        if !inside {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let pss_text = trimmed[..colon].trim().replace(',', "");
        let pss_text = pss_text.trim_end_matches('K');
        let Ok(pss) = pss_text.parse::<u64>() else {
            continue;
        };
        let rest = trimmed[colon + 1..].trim();
        let pid = rest
            .find("(pid ")
            .map(|position| {
                rest[position + 5..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .unwrap_or_default();
        let kind = rest
            .find("/ ")
            .map(|position| {
                rest[position + 2..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
                    .collect::<String>()
            })
            .unwrap_or_default();
        let name = rest
            .find(" (pid ")
            .map(|position| rest[..position].to_string())
            .unwrap_or_else(|| rest.to_string());
        out.push(RawProc {
            pss,
            name,
            pid,
            kind,
        });
    }
    out
}

fn extract_ps(env: &Env) -> Vec<RawProc> {
    let text = run_capture(&env.ps_bin, &["-A", "-o", "PID,NAME,RSS"]);
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3
            || !fields[0].bytes().all(|b| b.is_ascii_digit())
            || !fields[2].bytes().all(|b| b.is_ascii_digit())
        {
            continue;
        }
        out.push(RawProc {
            pss: fields[2].parse().unwrap_or(0),
            name: fields[1].to_string(),
            pid: fields[0].to_string(),
            kind: String::new(),
        });
    }
    out
}

fn extract_ps_default(env: &Env) -> Vec<RawProc> {
    let text = run_capture(&env.ps_bin, &["-A"]);
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 9
            || !fields[1].bytes().all(|b| b.is_ascii_digit())
            || !fields[4].bytes().all(|b| b.is_ascii_digit())
        {
            continue;
        }
        out.push(RawProc {
            pss: fields[4].parse().unwrap_or(0),
            name: fields[8].to_string(),
            pid: fields[1].to_string(),
            kind: String::new(),
        });
    }
    out
}

fn uid_from_user(user: &str) -> Option<String> {
    if !user.is_empty() && user.bytes().all(|b| b.is_ascii_digit()) {
        return Some(user.to_string());
    }
    if let Some(rest) = user.strip_prefix('u') {
        // Android user names look like u<user>_a<app> or u<user>_i<app>.
        let (user_part, rest_part) = rest.split_once('_')?;
        let user_id = user_part.parse::<u64>().ok()?;
        let mut chars = rest_part.chars();
        let kind = chars.next()?;
        let app_id = chars.as_str().parse::<u64>().ok()?;
        return match kind {
            'a' => Some((user_id * 100_000 + 10_000 + app_id).to_string()),
            'i' => Some((user_id * 100_000 + 90_000 + app_id).to_string()),
            _ => None,
        };
    }
    match user {
        "root" => Some("0".to_string()),
        "system" => Some("1000".to_string()),
        _ => None,
    }
}

fn build_uid_map(env: &Env) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let text = run_capture(&env.ps_bin, &["-A", "-o", "PID,UID"]);
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 2
            && fields[0].bytes().all(|b| b.is_ascii_digit())
            && fields[1].bytes().all(|b| b.is_ascii_digit())
        {
            map.insert(fields[0].to_string(), fields[1].to_string());
        }
    }
    if !map.is_empty() {
        return map;
    }
    let text = run_capture(&env.ps_bin, &["-A", "-o", "PID,USER"]);
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 || !fields[0].bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Some(uid) = uid_from_user(fields[1]) {
            map.insert(fields[0].to_string(), uid);
        }
    }
    map
}

fn build_raw(env: &Env) -> Result<Vec<Proc>> {
    let (mut raw, metric) = {
        let meminfo = extract_meminfo(env);
        if !meminfo.is_empty() {
            (meminfo, "pss")
        } else {
            let mut ps = extract_ps(env);
            if ps.is_empty() {
                ps = extract_ps_default(env);
            }
            (ps, "rss")
        }
    };
    if raw.is_empty() {
        bail!("cannot read process list");
    }
    let uid_map = build_uid_map(env);
    let boot = sys::read_to_string(&env.uptime_file)
        .and_then(|text| {
            text.split_whitespace()
                .next()
                .and_then(|value| value.split('.').next())
                .and_then(|value| value.parse::<u64>().ok())
        })
        .unwrap_or(0);
    let mut procs = Vec::new();
    for item in raw.drain(..) {
        let uid = uid_map
            .get(&item.pid)
            .cloned()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| uid_of(env, &item.pid));
        if uid.is_empty() {
            continue;
        }
        let adj = adj_of(env, &item.pid);
        let rss = rss_of(env, &item.pid);
        let uptime = uptime_of(env, &item.pid, boot);
        let state = state_of(&item.kind, &adj);
        procs.push(Proc {
            pkg: pkg_of(&item.name),
            pss: item.pss,
            pid: item.pid,
            name: item.name,
            uid,
            adj,
            state,
            metric: metric.to_string(),
            rss,
            uptime,
        });
    }
    Ok(procs)
}

fn state_priority(state: &str) -> u8 {
    match state {
        "foreground" => 5,
        "service" => 4,
        "background" => 3,
        "cached" => 2,
        "system" => 1,
        _ => 0,
    }
}

fn group_apps(env: &Env, procs: &[Proc]) -> Vec<String> {
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    let mut sums: HashMap<String, u64> = HashMap::new();
    let mut counts: HashMap<String, u64> = HashMap::new();
    let mut users: HashMap<String, bool> = HashMap::new();
    let mut states: HashMap<String, String> = HashMap::new();
    let mut base_pid: HashMap<String, String> = HashMap::new();
    let mut max_pid: HashMap<String, String> = HashMap::new();
    let mut max_pss: HashMap<String, i64> = HashMap::new();
    let mut metrics: HashMap<String, String> = HashMap::new();

    for proc in procs {
        if !seen.contains(&proc.pkg) {
            seen.insert(proc.pkg.clone());
            order.push(proc.pkg.clone());
            sums.insert(proc.pkg.clone(), 0);
            counts.insert(proc.pkg.clone(), 0);
            users.insert(proc.pkg.clone(), false);
            states.insert(proc.pkg.clone(), "cached".to_string());
            base_pid.insert(proc.pkg.clone(), String::new());
            max_pid.insert(proc.pkg.clone(), String::new());
            max_pss.insert(proc.pkg.clone(), -1);
            metrics.insert(proc.pkg.clone(), proc.metric.clone());
        }
        *sums.entry(proc.pkg.clone()).or_insert(0) += proc.pss;
        *counts.entry(proc.pkg.clone()).or_insert(0) += 1;
        if proc.uid.parse::<u64>().unwrap_or(0) >= 10_000 {
            users.insert(proc.pkg.clone(), true);
        }
        let current_state = states.get(&proc.pkg).cloned().unwrap_or_default();
        if state_priority(&proc.state) > state_priority(&current_state) {
            states.insert(proc.pkg.clone(), proc.state.clone());
        }
        if proc.name == proc.pkg {
            base_pid.insert(proc.pkg.clone(), proc.pid.clone());
        }
        let score = proc.pss as i64;
        if score > *max_pss.get(&proc.pkg).unwrap_or(&-1) {
            max_pss.insert(proc.pkg.clone(), score);
            max_pid.insert(proc.pkg.clone(), proc.pid.clone());
        }
    }

    let mut out = Vec::new();
    for pkg in order {
        let pid = if base_pid.get(&pkg).is_some_and(|value| !value.is_empty()) {
            base_pid.get(&pkg).cloned().unwrap_or_default()
        } else {
            max_pid.get(&pkg).cloned().unwrap_or_default()
        };
        out.push(format!(
            "A|{pkg}|{}|{}|{}|{}|{}|{}|{}",
            sums.get(&pkg).copied().unwrap_or(0),
            counts.get(&pkg).copied().unwrap_or(0),
            u8::from(users.get(&pkg).copied().unwrap_or(false)),
            states.get(&pkg).cloned().unwrap_or_default(),
            u8::from(is_protected(env, &pkg)),
            pid,
            metrics.get(&pkg).cloned().unwrap_or_default()
        ));
    }
    out
}

fn ensure_icons(env: &Env) {
    if !env.appicons_dex.exists() {
        return;
    }
    let script = sys::module_dir().join("bin/icon-boot.sh");
    if !script.exists() {
        return;
    }
    let marker = env.icon_dir.join(".last");
    let now = sys::unix_seconds();
    let last = sys::read_trim(&marker)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    if now.saturating_sub(last) <= 600 {
        return;
    }
    // Detach from the WebUI session so a SIGHUP does not kill the helper.
    let mut command = if sys::command_exists("setsid") {
        let mut command = std::process::Command::new("setsid");
        command.arg("sh").arg(&script).arg("--now");
        command
    } else {
        let mut command = std::process::Command::new("sh");
        command.arg(&script).arg("--now");
        command
    };
    let _ = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn read_lines(path: &Path) -> Vec<String> {
    sys::read_to_string(path)
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn append_unique(path: &Path, line: &str) {
    let mut text = sys::read_to_string(path).unwrap_or_default();
    if text.lines().any(|candidate| candidate == line) {
        return;
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(line);
    text.push('\n');
    let _ = sys::write_atomic(path, text.as_bytes());
}

fn remove_line(path: &Path, line: &str) {
    let lines = read_lines(path);
    let kept: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|candidate| *candidate != line)
        .collect();
    let mut data = kept.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    let _ = sys::write_atomic(path, data.as_bytes());
}

fn cmd_list(env: &Env) -> Result<i32> {
    ensure_icons(env);
    let procs = build_raw(env)?;
    for line in group_apps(env, &procs) {
        println!("{line}");
    }
    for proc in &procs {
        println!(
            "Q|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            proc.pkg,
            proc.pid,
            proc.name,
            proc.pss,
            proc.rss,
            proc.adj,
            proc.uptime,
            proc.state,
            proc.uid
        );
    }
    Ok(0)
}

fn cmd_details(env: &Env, want: &str) -> Result<i32> {
    if want.is_empty() {
        bail!("package required");
    }
    ensure_icons(env);
    let procs = build_raw(env)?;
    let filtered: Vec<&Proc> = procs.iter().filter(|proc| proc.pkg == want).collect();
    if filtered.is_empty() {
        bail!("app not found");
    }
    let mut sum = 0u64;
    let mut count = 0u64;
    let mut user = false;
    let mut state = "cached".to_string();
    let mut main = String::new();
    let mut max_pss = -1i64;
    let mut max_pid = String::new();
    for proc in &filtered {
        sum += proc.pss;
        count += 1;
        if proc.uid.parse::<u64>().unwrap_or(0) >= 10_000 {
            user = true;
        }
        if state_priority(&proc.state) > state_priority(&state) {
            state = proc.state.clone();
        }
        if proc.name == want {
            main = proc.pid.clone();
        }
        if proc.pss as i64 > max_pss {
            max_pss = proc.pss as i64;
            max_pid = proc.pid.clone();
        }
    }
    for proc in &filtered {
        println!(
            "P|{}|{}|{}|{}|{}|{}|{}|{}",
            proc.pid, proc.name, proc.pss, proc.rss, proc.adj, proc.uptime, proc.state, proc.uid
        );
    }
    if main.is_empty() {
        main = max_pid;
    }
    println!(
        "A|{want}|{sum}|{count}|{}|{state}|{}|{main}",
        u8::from(user),
        u8::from(is_protected(env, want))
    );
    Ok(0)
}

fn validate_pkg(pkg: &str) -> Result<()> {
    if pkg.is_empty()
        || !pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        bail!("invalid package: {pkg}");
    }
    Ok(())
}

fn cmd_force_stop(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if is_protected(env, pkg) {
        bail!("protected package: {pkg}");
    }
    if !succeeds(&env.am_bin, &["force-stop", pkg]) {
        bail!("force-stop failed: {pkg}");
    }
    println!("ok");
    Ok(0)
}

fn cmd_kill(env: &Env, pid: &str) -> Result<i32> {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        bail!("invalid pid: {pid}");
    }
    let cmdline = env.proc_dir.join(pid).join("cmdline");
    if !cmdline.is_file() {
        bail!("process not found: {pid}");
    }
    let name = sys::read_cmdline(&cmdline)
        .and_then(|parts| parts.first().cloned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| read_proc(env, pid, "comm"));
    let pkg = pkg_of(&name);
    if is_protected(env, &pkg) {
        bail!("protected package: {pkg}");
    }
    let uid = uid_of(env, pid);
    if uid.is_empty() || !uid.bytes().all(|b| b.is_ascii_digit()) {
        bail!("cannot read uid for pid {pid}");
    }
    if uid.parse::<u64>().unwrap_or(0) < 10_000 {
        bail!("only user apps can be killed (uid {uid})");
    }
    if !succeeds(&env.kill_bin, &["-9", pid]) {
        bail!("kill failed: {pid}");
    }
    println!("ok");
    Ok(0)
}

fn cmd_open(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if succeeds(
        &env.monkey_bin,
        &["-p", pkg, "-c", "android.intent.category.LAUNCHER", "1"],
    ) {
        println!("ok");
        return Ok(0);
    }
    if !succeeds(
        &env.am_bin,
        &[
            "start",
            "-a",
            "android.intent.action.MAIN",
            "-c",
            "android.intent.category.LAUNCHER",
            "-p",
            pkg,
        ],
    ) {
        bail!("open failed: {pkg}");
    }
    println!("ok");
    Ok(0)
}

fn cmd_appinfo(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    let data = format!("package:{pkg}");
    if !succeeds(
        &env.am_bin,
        &[
            "start",
            "-a",
            "android.settings.APPLICATION_DETAILS_SETTINGS",
            "-d",
            data.as_str(),
        ],
    ) {
        bail!("appinfo failed: {pkg}");
    }
    println!("ok");
    Ok(0)
}

fn cmd_packages(env: &Env) -> Result<i32> {
    ensure_icons(env);
    let system = run_capture(&env.pm_bin, &["list", "packages", "-s"]);
    let disabled_text = run_capture(&env.pm_bin, &["list", "packages", "-d"]);
    let disabled: HashSet<String> = disabled_text
        .lines()
        .filter_map(|line| line.strip_prefix("package:"))
        .map(str::to_string)
        .collect();
    let mut packages: Vec<String> = system
        .lines()
        .filter_map(|line| line.strip_prefix("package:"))
        .map(str::to_string)
        .collect();
    packages.sort();
    for pkg in packages {
        println!(
            "P|{pkg}|1|{}|{}",
            u8::from(disabled.contains(&pkg)),
            u8::from(is_protected(env, &pkg))
        );
    }
    Ok(0)
}

fn cmd_disable(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if is_protected(env, pkg) {
        bail!("protected package: {pkg}");
    }
    if !succeeds(&env.pm_bin, &["disable-user", "--user", "0", pkg]) {
        bail!("disable failed: {pkg}");
    }
    let _ = fs::create_dir_all(&env.data_dir);
    append_unique(&env.debloat_bak, pkg);
    println!("ok");
    Ok(0)
}

fn cmd_enable(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if !succeeds(&env.pm_bin, &["enable", pkg]) {
        bail!("enable failed: {pkg}");
    }
    remove_line(&env.debloat_bak, pkg);
    println!("ok");
    Ok(0)
}

fn restore_debloat(env: &Env) {
    if env.debloat_bak.exists() {
        for pkg in read_lines(&env.debloat_bak) {
            if !pkg.is_empty() {
                let _ = succeeds(&env.pm_bin, &["enable", &pkg]);
            }
        }
        let _ = sys::write_atomic(&env.debloat_bak, b"");
    }
}

fn cmd_restore_debloat(env: &Env) -> Result<i32> {
    restore_debloat(env);
    println!("ok");
    Ok(0)
}

fn valid_pkg_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}

// dumpsys jobscheduler/alarm also mention bare uids (u0a123, 1000). A real
// package name has a dot; "android" is the only dotless one we keep.
fn plausible_pkg(pkg: &str) -> bool {
    pkg == "android" || pkg.contains('.')
}

fn cmd_autostart(env: &Env) -> Result<i32> {
    ensure_icons(env);
    let _ = fs::create_dir_all(&env.data_dir);
    let mut disabled = HashSet::new();
    for path in [
        &env.autostart_appop_bak,
        &env.autostart_comp_bak,
        &env.autostart_extra_bak,
    ] {
        for line in read_lines(path) {
            if let Some(first) = line.split('|').next() {
                if !first.is_empty() {
                    disabled.insert(first.to_string());
                }
            }
        }
    }
    for line in read_lines(&env.autostart_full_bak) {
        if !line.is_empty() {
            disabled.insert(line);
        }
    }

    let mut boot = HashSet::new();
    for intent in [
        "android.intent.action.BOOT_COMPLETED",
        "android.intent.action.LOCKED_BOOT_COMPLETED",
        "android.intent.action.MY_PACKAGE_REPLACED",
        "android.intent.action.QUICKBOOT_POWERON",
    ] {
        let text = run_capture(
            &env.cmd_bin,
            &["package", "query-receivers", "--brief", "-a", intent],
        );
        for line in text.lines() {
            let pkg = line.split('/').next().unwrap_or("");
            if valid_pkg_name(pkg) {
                boot.insert(pkg.to_string());
            }
        }
    }
    if boot.is_empty() {
        let text = run_capture(&env.dumpsys_bin, &["package"]);
        let mut current = String::new();
        let mut receiver = false;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("  Package [") {
                current = rest.split(']').next().unwrap_or("").to_string();
                receiver = false;
                continue;
            }
            if line.contains("Receiver Resolver Table:") {
                receiver = true;
                continue;
            }
            if line.starts_with("  ") && line.contains("Resolver Table:") {
                receiver = false;
            }
            if receiver
                && (line.contains("BOOT_COMPLETED")
                    || line.contains("LOCKED_BOOT_COMPLETED")
                    || line.contains("MY_PACKAGE_REPLACED")
                    || line.contains("QUICKBOOT_POWERON"))
                && valid_pkg_name(&current)
            {
                boot.insert(current.clone());
            }
        }
    }

    let mut jobs = HashSet::new();
    for line in run_capture(&env.dumpsys_bin, &["jobscheduler"]).lines() {
        for token in line.split_whitespace() {
            if let Some((pkg, _)) = token.split_once('/') {
                let pkg = pkg.trim_start_matches(|c: char| {
                    !(c.is_ascii_alphanumeric() || c == '.' || c == '_')
                });
                if valid_pkg_name(pkg) && plausible_pkg(pkg) {
                    jobs.insert(pkg.to_string());
                }
            }
        }
    }
    let mut alarms = HashSet::new();
    for line in run_capture(&env.dumpsys_bin, &["alarm"]).lines() {
        for token in line.split_whitespace() {
            if let Some((pkg, _)) = token.split_once('/') {
                let pkg = pkg.trim_start_matches(|c: char| {
                    !(c.is_ascii_alphanumeric() || c == '.' || c == '_')
                });
                if valid_pkg_name(pkg) && plausible_pkg(pkg) {
                    alarms.insert(pkg.to_string());
                }
            }
        }
    }
    let mut persistent = HashSet::new();
    let package_text = run_capture(&env.dumpsys_bin, &["package"]);
    let mut current = String::new();
    for line in package_text.lines() {
        if let Some(rest) = line.strip_prefix("  Package [") {
            current = rest.split(']').next().unwrap_or("").to_string();
            continue;
        }
        if line.contains("flags=[") && line.contains("PERSISTENT") && valid_pkg_name(&current) {
            persistent.insert(current.clone());
        }
    }
    let mut allow = HashSet::new();
    for line in run_capture(&env.cmd_bin, &["deviceidle", "whitelist"]).lines() {
        if let Some(second) = line.split(',').nth(1) {
            if valid_pkg_name(second) {
                allow.insert(second.to_string());
            }
        }
    }

    let mut all: Vec<String> = boot
        .iter()
        .chain(jobs.iter())
        .chain(alarms.iter())
        .chain(disabled.iter())
        .chain(persistent.iter())
        .chain(allow.iter())
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    all.sort();
    for pkg in all {
        println!(
            "P|{pkg}|{}|{}|{}|{}|{}|{}|{}",
            u8::from(boot.contains(&pkg)),
            u8::from(jobs.contains(&pkg)),
            u8::from(alarms.contains(&pkg)),
            u8::from(disabled.contains(&pkg)),
            u8::from(persistent.contains(&pkg)),
            u8::from(allow.contains(&pkg)),
            u8::from(is_protected(env, &pkg))
        );
    }
    Ok(0)
}

fn appop_mode(env: &Env, pkg: &str, key: &str) -> String {
    let output = run_capture(&env.cmd_bin, &["appops", "get", pkg, key]);
    let value = output
        .split_once(':')
        .map(|(_, value)| value.trim())
        .unwrap_or("");
    let value = value.split(';').next().unwrap_or("").trim();
    let value = value.split_whitespace().next().unwrap_or("");
    match value {
        "0" | "allow" => "allow",
        "1" | "ignore" => "ignore",
        "2" | "deny" => "deny",
        "3" | "default" => "default",
        "foreground" => "foreground",
        _ => "default",
    }
    .to_string()
}

fn cmd_autostart_disable(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if is_protected(env, pkg) {
        bail!("protected package: {pkg}");
    }
    let _ = fs::create_dir_all(&env.data_dir);
    let mode = appop_mode(env, pkg, "RUN_ANY_IN_BACKGROUND");
    let foreground = appop_mode(env, pkg, "START_FOREGROUND");
    let bucket = {
        let value = run_capture(&env.am_bin, &["get-standby-bucket", pkg]);
        let value = value.trim();
        match value {
            "active" | "working_set" | "frequent" | "rare" | "restricted" | "never" => {
                value.to_string()
            }
            _ => "active".to_string(),
        }
    };
    let mut whitelist = "0".to_string();
    for line in run_capture(&env.cmd_bin, &["deviceidle", "whitelist"]).lines() {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() >= 2 && fields[1] == pkg {
            whitelist = match fields[0] {
                "system" => "system".to_string(),
                "user" => "user".to_string(),
                _ => "0".to_string(),
            };
            break;
        }
    }
    if !succeeds(
        &env.cmd_bin,
        &["appops", "set", pkg, "RUN_ANY_IN_BACKGROUND", "ignore"],
    ) {
        bail!("appops set failed for {pkg}");
    }
    let after = appop_mode(env, pkg, "RUN_ANY_IN_BACKGROUND");
    if after != "ignore" {
        bail!("appops not applied for {pkg} (mode={after})");
    }
    let appop_line = format!("{pkg}|{mode}");
    if !read_lines(&env.autostart_appop_bak)
        .iter()
        .any(|line| line.split('|').next() == Some(pkg))
    {
        let _ = sys::append_line(&env.autostart_appop_bak, &appop_line);
    }
    let _ = succeeds(
        &env.cmd_bin,
        &["appops", "set", pkg, "START_FOREGROUND", "ignore"],
    );
    let _ = succeeds(&env.am_bin, &["set-standby-bucket", pkg, "restricted"]);
    let negative = format!("-{pkg}");
    let _ = succeeds(
        &env.cmd_bin,
        &["deviceidle", "whitelist", negative.as_str()],
    );
    let extra_line = format!("{pkg}|{foreground}|{bucket}|{whitelist}");
    if !read_lines(&env.autostart_extra_bak)
        .iter()
        .any(|line| line.split('|').next() == Some(pkg))
    {
        let _ = sys::append_line(&env.autostart_extra_bak, &extra_line);
    }
    for intent in [
        "android.intent.action.BOOT_COMPLETED",
        "android.intent.action.LOCKED_BOOT_COMPLETED",
        "android.intent.action.MY_PACKAGE_REPLACED",
        "android.intent.action.QUICKBOOT_POWERON",
    ] {
        let text = run_capture(
            &env.cmd_bin,
            &["package", "query-receivers", "--brief", "-a", intent],
        );
        for component in text.lines() {
            if !component.starts_with(&format!("{pkg}/")) {
                continue;
            }
            let component_line = format!("{pkg}|{component}");
            if !read_lines(&env.autostart_comp_bak)
                .iter()
                .any(|line| line == &component_line)
            {
                let _ = sys::append_line(&env.autostart_comp_bak, &component_line);
            }
            let _ = succeeds(&env.pm_bin, &["disable", "--user", "0", component]);
        }
    }
    let _ = succeeds(&env.am_bin, &["force-stop", pkg]);
    println!("ok");
    Ok(0)
}

fn autostart_enable_impl(env: &Env, pkg: &str) -> Result<()> {
    validate_pkg(pkg)?;
    if read_lines(&env.autostart_full_bak)
        .iter()
        .any(|line| line == pkg)
    {
        let _ = succeeds(&env.pm_bin, &["enable", "--user", "0", pkg]);
        remove_line(&env.autostart_full_bak, pkg);
    }
    let mode = read_lines(&env.autostart_appop_bak)
        .iter()
        .find_map(|line| {
            let mut fields = line.split('|');
            if fields.next() == Some(pkg) {
                fields.next().map(str::to_string)
            } else {
                None
            }
        })
        .unwrap_or_else(|| "default".to_string());
    let _ = succeeds(
        &env.cmd_bin,
        &["appops", "set", pkg, "RUN_ANY_IN_BACKGROUND", &mode],
    );
    remove_prefix_line(&env.autostart_appop_bak, pkg);

    let extra = read_lines(&env.autostart_extra_bak)
        .into_iter()
        .find(|line| line.split('|').next() == Some(pkg));
    let (foreground, bucket, whitelist) = extra
        .as_deref()
        .map(|line| {
            let fields: Vec<&str> = line.split('|').collect();
            (
                fields.get(1).copied().unwrap_or("default").to_string(),
                fields.get(2).copied().unwrap_or("active").to_string(),
                fields.get(3).copied().unwrap_or("0").to_string(),
            )
        })
        .unwrap_or_else(|| ("default".to_string(), "active".to_string(), "0".to_string()));
    let _ = succeeds(
        &env.cmd_bin,
        &["appops", "set", pkg, "START_FOREGROUND", &foreground],
    );
    let _ = succeeds(&env.am_bin, &["set-standby-bucket", pkg, &bucket]);
    if whitelist == "user" || whitelist == "1" {
        let positive = format!("+{pkg}");
        let _ = succeeds(
            &env.cmd_bin,
            &["deviceidle", "whitelist", positive.as_str()],
        );
    }
    remove_prefix_line(&env.autostart_extra_bak, pkg);

    let components: Vec<String> = read_lines(&env.autostart_comp_bak)
        .into_iter()
        .filter(|line| line.split('|').next() == Some(pkg))
        .filter_map(|line| {
            line.split_once('|')
                .map(|(_, component)| component.to_string())
        })
        .collect();
    for component in components {
        let _ = succeeds(&env.pm_bin, &["enable", "--user", "0", &component]);
    }
    remove_prefix_line(&env.autostart_comp_bak, pkg);
    Ok(())
}

fn cmd_autostart_enable(env: &Env, pkg: &str) -> Result<i32> {
    autostart_enable_impl(env, pkg)?;
    println!("ok");
    Ok(0)
}

fn cmd_restore_all(env: &Env) -> Result<i32> {
    restore_debloat(env);
    let mut seen = HashSet::new();
    let mut pkgs: Vec<String> = Vec::new();
    for path in [
        &env.autostart_appop_bak,
        &env.autostart_comp_bak,
        &env.autostart_extra_bak,
    ] {
        for line in read_lines(path) {
            if let Some(first) = line.split('|').next() {
                if !first.is_empty() && seen.insert(first.to_string()) {
                    pkgs.push(first.to_string());
                }
            }
        }
    }
    for line in read_lines(&env.autostart_full_bak) {
        if !line.is_empty() && seen.insert(line.clone()) {
            pkgs.push(line);
        }
    }
    for pkg in pkgs {
        let _ = autostart_enable_impl(env, &pkg);
    }
    println!("ok");
    Ok(0)
}

fn remove_prefix_line(path: &Path, pkg: &str) {
    let lines = read_lines(path);
    let kept: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.split('|').next() != Some(pkg))
        .collect();
    let mut data = kept.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    let _ = sys::write_atomic(path, data.as_bytes());
}

fn cmd_autostart_disable_full(env: &Env, pkg: &str) -> Result<i32> {
    validate_pkg(pkg)?;
    if is_protected(env, pkg) {
        bail!("protected package: {pkg}");
    }
    let _ = fs::create_dir_all(&env.data_dir);
    if !succeeds(&env.pm_bin, &["disable-user", "--user", "0", pkg]) {
        bail!("pm disable-user failed for {pkg}");
    }
    append_unique(&env.autostart_full_bak, pkg);
    // Keep the debloat backup in sync so "restore-debloat" also re-enables
    // apps disabled through the Autostart tab.
    append_unique(&env.debloat_bak, pkg);
    let _ = succeeds(&env.am_bin, &["force-stop", pkg]);
    println!("ok");
    Ok(0)
}

fn cmd_icons(env: &Env) -> Result<i32> {
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(&env.icon_dir) {
        for entry in entries.flatten() {
            if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "png")
            {
                count += 1;
            }
        }
    }
    let last = sys::read_trim(&env.icon_dir.join(".last")).unwrap_or_default();
    let app_process = if sys::command_exists("app_process") {
        "app_process"
    } else if sys::command_exists("app_process64") {
        "app_process64"
    } else {
        ""
    };
    println!("dir={}", env.icon_dir.display());
    println!("count={count}");
    println!("last={last}");
    println!("dex={}", env.appicons_dex.display());
    println!("app_process={app_process}");
    Ok(0)
}

pub fn run(args: &[String]) -> Result<i32> {
    let env = Env::new();
    let command = args.first().map(String::as_str).unwrap_or("list");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    let arg = |index: usize| rest.get(index).map(String::as_str).unwrap_or("");
    match command {
        "list" => cmd_list(&env),
        "details" => cmd_details(&env, arg(0)),
        "force-stop" => cmd_force_stop(&env, arg(0)),
        "kill" => cmd_kill(&env, arg(0)),
        "open" => cmd_open(&env, arg(0)),
        "appinfo" => cmd_appinfo(&env, arg(0)),
        "packages" => cmd_packages(&env),
        "disable" => cmd_disable(&env, arg(0)),
        "enable" => cmd_enable(&env, arg(0)),
        "restore-debloat" => cmd_restore_debloat(&env),
        "restore-all" => cmd_restore_all(&env),
        "autostart" => cmd_autostart(&env),
        "autostart-disable" => cmd_autostart_disable(&env, arg(0)),
        "autostart-disable-full" => cmd_autostart_disable_full(&env, arg(0)),
        "autostart-enable" => cmd_autostart_enable(&env, arg(0)),
        "icons" => cmd_icons(&env),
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
    use super::uid_from_user;

    #[test]
    fn maps_android_user_names_to_uids() {
        assert_eq!(uid_from_user("u0_a123").as_deref(), Some("10123"));
        assert_eq!(uid_from_user("u0_i5").as_deref(), Some("90005"));
        assert_eq!(uid_from_user("u10_a0").as_deref(), Some("1010000"));
        assert_eq!(uid_from_user("10123").as_deref(), Some("10123"));
        assert_eq!(uid_from_user("root").as_deref(), Some("0"));
        assert_eq!(uid_from_user("system").as_deref(), Some("1000"));
        assert_eq!(uid_from_user("u0_x1"), None);
        assert_eq!(uid_from_user("u0_a"), None);
        assert_eq!(uid_from_user("u_a1"), None);
    }
}
