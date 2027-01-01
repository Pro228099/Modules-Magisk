//! `hostsctl` — systemless hosts editor, subscriptions and updater.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use anyhow::{bail, Context, Result};

use crate::sys;

pub const USAGE: &str = "\
hostsctl — управление systemless hosts

  status                     состояние в JSON
  list                       записи: B|M <TAB> ip <TAB> домен
  add block <домен>          заблокировать (0.0.0.0)
  add block-subs <домен>     блок + частые поддомены (www, m, api…)
  add map <ip> <домен>       перенаправить на ip
  remove <домен>             удалить запись из блока редактора
  remove-domain <домен>      удалить домен из hosts целиком (снова через DNS)
  exclude-list               исключения подписок (по строке)
  exclude-remove <домен>     снять домен с исключений
  list-all                   все записи файла (ip<TAB>домен)
  clear block|map|all        очистить список
  import block|map <base64>  массовый импорт (по строке: домен, ip домен…)
  adopt                      перенести записи вне маркеров в управляемую секцию
  raw                        содержимое файла hosts
  path                       путь к файлу hosts
  ensure                     создать hosts-модуль, если его нет
  enable                     снять флаги disable/remove с hosts-модуля
  apply                      применить сейчас (bind mount), если нужно
  pause                      временно отключить блокировку, сохранив список
  resume                     включить блокировку обратно
  uninstall                  убрать блоки и пометить наш hosts-модуль на удаление
  subs-list                  подписки: url<TAB>доменов<TAB>cached
  subs-add <url>             добавить подписку и загрузить
  subs-remove <url>          удалить подписку
  subs-clear                 удалить все подписки
  subs-update                обновить все подписки
  version                    текущая версия модуля
  install-zip <path>         установить модуль из zip
  update-action              проверить и установить обновление (Action)";

const BEGIN_MARK: &str = "# >>> modules_magisk >>>";
const END_MARK: &str = "# <<< modules_magisk <<<";
const SUBS_BEGIN_MARK: &str = "# >>> modules_magisk subs >>>";
const SUBS_END_MARK: &str = "# <<< modules_magisk subs <<<";
const SUBDOMAIN_PREFIXES: &[&str] = &[
    "www",
    "m",
    "mobile",
    "wap",
    "api",
    "cdn",
    "static",
    "img",
    "images",
    "media",
    "assets",
    "app",
    "ads",
    "ad",
    "adsrv",
    "adserver",
    "tracking",
    "tracker",
    "analytics",
    "telemetry",
    "beacon",
    "beacons",
    "pixel",
    "stats",
    "metrics",
    "secure",
    "login",
    "account",
    "auth",
    "sso",
    "mail",
    "smtp",
    "imap",
    "pop",
    "webmail",
    "files",
    "download",
    "downloads",
    "upload",
    "uploads",
    "store",
    "shop",
    "pay",
    "payment",
    "checkout",
    "blog",
    "news",
    "forum",
    "support",
    "help",
    "docs",
    "wiki",
    "dev",
    "test",
    "staging",
    "beta",
    "admin",
    "panel",
    "dashboard",
    "portal",
    "video",
    "stream",
    "live",
    "tv",
    "music",
    "play",
    "search",
    "maps",
    "chat",
    "ws",
    "socket",
    "push",
    "notify",
    "gateway",
    "edge",
    "origin",
    "proxy",
    "vpn",
    "remote",
    "ns1",
    "ns2",
    "dns",
    "mx",
];

struct Env {
    sys_hosts: PathBuf,
    conf_dir: PathBuf,
    target_cache: PathBuf,
    modules_dir: PathBuf,
    subs_conf: PathBuf,
    subs_cache: PathBuf,
    exclude_file: PathBuf,
    pause_flag: PathBuf,
    pause_file: PathBuf,
    live_cache: PathBuf,
    update_json_url: String,
    releases_url: String,
}

impl Env {
    fn new() -> Self {
        let adb_dir = sys::env_path("HOSTS_ADB_DIR", "/data/adb");
        let conf_dir = sys::env_path(
            "HOSTS_CONF_DIR",
            adb_dir.join("modules_magisk").join("hosts"),
        );
        Self {
            target_cache: conf_dir.join("target"),
            subs_conf: conf_dir.join("subs.conf"),
            subs_cache: conf_dir.join("subs.cache"),
            exclude_file: conf_dir.join("exclude"),
            pause_flag: conf_dir.join("paused"),
            pause_file: conf_dir.join("paused.blocks"),
            live_cache: conf_dir.join("live.cache"),
            sys_hosts: sys::env_path("HOSTS_SYS_HOSTS", "/system/etc/hosts"),
            modules_dir: adb_dir.join("modules"),
            conf_dir,
            update_json_url: sys::env_string(
                "HOSTS_UPDATE_JSON",
                "https://raw.githubusercontent.com/Pro228099/Modules-Magisk/main/update.json",
            ),
            releases_url: sys::env_string(
                "HOSTS_RELEASES_URL",
                "https://github.com/Pro228099/Modules-Magisk/releases/latest",
            ),
        }
    }

    fn init_conf(&self) {
        let _ = fs::create_dir_all(&self.conf_dir);
    }
}

fn normalize_domain(raw: &str) -> String {
    let mut value = raw.trim().to_lowercase();
    if let Some(index) = value.find("://") {
        let scheme = &value[..index];
        if !scheme.is_empty()
            && scheme
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase())
            && scheme.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-')
            })
        {
            value = value[index + 3..].to_string();
        }
    }
    if let Some(rest) = value.strip_prefix("*.") {
        value = rest.to_string();
    }
    if let Some(index) = value.find(['/', '?', '#']) {
        value.truncate(index);
    }
    if let Some(index) = value.rfind(':') {
        if value[index + 1..].bytes().all(|b| b.is_ascii_digit()) && !value[index + 1..].is_empty()
        {
            value.truncate(index);
        }
    }
    value.trim_end_matches('.').to_string()
}

fn valid_domain(domain: &str) -> bool {
    if domain.is_empty() || domain.len() > 253 {
        return false;
    }
    if !domain
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
    {
        return false;
    }
    if domain.starts_with('.') || domain.contains("..") || domain.ends_with('-') {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for (index, label) in labels.iter().enumerate() {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        let first = label.chars().next().unwrap_or(' ');
        let last = label.chars().last().unwrap_or(' ');
        if !first.is_ascii_alphanumeric() || !last.is_ascii_alphanumeric() {
            return false;
        }
        if !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        {
            return false;
        }
        if index + 1 == labels.len() {
            let tld = *label;
            let ok =
                (tld.len() >= 2 && tld.len() <= 63 && tld.chars().all(|c| c.is_ascii_lowercase()))
                    || (tld.starts_with("xn--")
                        && (2..=59).contains(&tld.len().saturating_sub(4))
                        && tld[4..]
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
            if !ok {
                return false;
            }
        }
    }
    true
}

fn valid_ipv4(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part.len() <= 3
            && part.bytes().all(|b| b.is_ascii_digit())
            // Reject octal-looking octets like "001", matching the WebUI.
            && !(part.len() > 1 && part.starts_with('0'))
            && part.parse::<u16>().map(|n| n <= 255).unwrap_or(false)
    })
}

fn valid_ipv6(value: &str) -> bool {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_hexdigit() || c == ':') {
        return false;
    }
    if !value.contains(':') {
        return false;
    }
    let parts: Vec<&str> = value.split("::").collect();
    if parts.len() > 2 {
        return false;
    }
    let mut total = 0usize;
    for part in &parts {
        if part.is_empty() {
            continue;
        }
        for group in part.split(':') {
            if group.is_empty() || group.len() > 4 {
                return false;
            }
            if !group.chars().all(|c| c.is_ascii_hexdigit()) {
                return false;
            }
            total += 1;
        }
    }
    if parts.len() == 2 {
        total < 8
    } else {
        total == 8
    }
}

fn valid_ip(value: &str) -> bool {
    valid_ipv4(value) || valid_ipv6(value)
}

fn valid_subs_domain(domain: &str) -> bool {
    if domain.is_empty() {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for (index, label) in labels.iter().enumerate() {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        let first = label.chars().next().unwrap_or(' ');
        let last = label.chars().last().unwrap_or(' ');
        if !first.is_ascii_alphanumeric() || !last.is_ascii_alphanumeric() {
            return false;
        }
        if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
        if index + 1 == labels.len()
            && (label.len() < 2 || !label.chars().all(|c| c.is_ascii_lowercase()))
        {
            return false;
        }
    }
    true
}

fn module_dir_of(target: &Path) -> Option<PathBuf> {
    target.parent()?.parent()?.parent().map(Path::to_path_buf)
}

/// True only for the hosts module this tool created itself (see
/// `ensure_target`). Foreign hosts providers must never be removed.
fn module_is_ours(target: &Path) -> bool {
    let Some(dir) = module_dir_of(target) else {
        return false;
    };
    let Some(text) = sys::read_to_string(&dir.join("module.prop")) else {
        return false;
    };
    let mut id = String::new();
    let mut author = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("id=") {
            id = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("author=") {
            author = value.trim().to_string();
        }
    }
    id == "hosts" && author == "Modules Magisk"
}

fn current_version_code() -> u64 {
    let path = sys::module_dir().join("module.prop");
    sys::read_to_string(&path)
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("versionCode=")
                    .and_then(|value| value.parse::<u64>().ok())
            })
        })
        .unwrap_or(0)
}

fn cache_target(env: &Env, target: &Path) {
    env.init_conf();
    let _ = sys::write_atomic(
        &env.target_cache,
        format!("{}\n", target.display()).as_bytes(),
    );
}

/// A module marked for removal is gone after the next reboot, so its hosts file
/// must not be adopted as the target anymore.
fn marked_for_removal(target: &Path) -> bool {
    module_dir_of(target)
        .map(|dir| dir.join("remove").exists())
        .unwrap_or(false)
}

fn find_existing_target(env: &Env) -> Option<PathBuf> {
    if let Some(cached) = sys::read_trim(&env.target_cache) {
        if !cached.is_empty() {
            let path = PathBuf::from(&cached);
            if path.is_file() && !marked_for_removal(&path) {
                return Some(path);
            }
        }
    }
    let preferred = env.modules_dir.join("hosts/system/etc/hosts");
    if preferred.is_file() && !marked_for_removal(&preferred) {
        return Some(preferred);
    }
    // `fs::read_dir` order is not stable, so several hosts providers would
    // give a different target on every call. Sort by module name instead.
    let Ok(entries) = fs::read_dir(&env.modules_dir) else {
        return None;
    };
    let mut modules: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    modules.sort();
    for dir in modules {
        // A disabled module still holds the live file, so only `remove` is
        // skipped here.
        if dir.join("remove").exists() {
            continue;
        }
        let candidate = dir.join("system/etc/hosts");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn ensure_target(env: &Env) -> Result<PathBuf> {
    if let Some(target) = find_existing_target(env) {
        cache_target(env, &target);
        return Ok(target);
    }
    let module_dir = env.modules_dir.join("hosts");
    let hosts_dir = module_dir.join("system/etc");
    fs::create_dir_all(&hosts_dir)
        .with_context(|| format!("не удалось создать {}", hosts_dir.display()))?;
    let module_prop = module_dir.join("module.prop");
    if !module_prop.exists() {
        sys::write_atomic(
            &module_prop,
            b"id=hosts\nname=Systemless Hosts\nversion=1.0\nversionCode=1\nauthor=Modules Magisk\ndescription=Systemless hosts (managed by Modules Magisk)\n",
        )?;
    }
    let hosts_file = hosts_dir.join("hosts");
    if !hosts_file.exists() {
        if env.sys_hosts.is_file() {
            let data = fs::read(&env.sys_hosts)?;
            sys::write_in_place(&hosts_file, &data)?;
        } else {
            sys::write_in_place(&hosts_file, b"127.0.0.1 localhost\n::1 localhost\n")?;
        }
    }
    for dir in [&module_dir, &module_dir.join("system"), &hosts_dir] {
        sys::set_mode(dir, 0o755);
    }
    sys::set_mode(&hosts_file, 0o644);
    // We just (re)created this module, so a stale `remove` flag would delete it
    // on the next boot together with the records it holds.
    let _ = fs::remove_file(module_dir.join("remove"));
    cache_target(env, &hosts_file);
    Ok(hosts_file)
}

fn target_or_create(env: &Env) -> Result<PathBuf> {
    match find_existing_target(env) {
        Some(target) => {
            cache_target(env, &target);
            Ok(target)
        }
        None => ensure_target(env),
    }
}

fn active_blocks_file(env: &Env) -> Result<PathBuf> {
    if env.pause_flag.is_file() && env.pause_file.is_file() {
        Ok(env.pause_file.clone())
    } else {
        target_or_create(env)
    }
}

/// The file the editor would read, without creating anything: the pause
/// snapshot while paused, otherwise the target. `None` when we have no file.
fn active_file_if_any(env: &Env) -> Option<PathBuf> {
    if env.pause_flag.is_file() && env.pause_file.is_file() {
        return Some(env.pause_file.clone());
    }
    find_existing_target(env).filter(|path| path.is_file())
}

/// Hosts of the managed section, or an empty set when there is no file yet.
fn managed_hosts(env: &Env) -> HashSet<String> {
    active_file_if_any(env)
        .map(|path| {
            list_entries(&path)
                .into_iter()
                .map(|(_, host)| host)
                .collect()
        })
        .unwrap_or_default()
}

/// True when any `ip host…` line mentions the host, inside a marker section or
/// not (foreign records included).
fn file_has_host(text: &str, host: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        trimmed
            .split_whitespace()
            .skip(1)
            .any(|field| field.to_lowercase() == host)
    })
}

fn list_block_text(text: &str, begin: &str, end: &str) -> Vec<(String, String)> {
    let mut inside = false;
    let mut out = Vec::new();
    for raw in text.lines() {
        if raw == begin {
            inside = true;
            continue;
        }
        if raw == end {
            inside = false;
            continue;
        }
        if !inside {
            continue;
        }
        let line = raw.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.is_empty() {
            continue;
        }
        let ip = fields[0].to_string();
        for host in fields.iter().skip(1) {
            out.push((ip.clone(), host.to_lowercase()));
        }
    }
    out
}

fn list_block(file: &Path, begin: &str, end: &str) -> Vec<(String, String)> {
    list_block_text(&sys::read_to_string(file).unwrap_or_default(), begin, end)
}

fn list_entries(file: &Path) -> Vec<(String, String)> {
    list_block(file, BEGIN_MARK, END_MARK)
}

fn list_subs(file: &Path) -> Vec<(String, String)> {
    list_block(file, SUBS_BEGIN_MARK, SUBS_END_MARK)
}

fn list_entries_all_text(text: &str) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (ip, host) in list_block_text(text, BEGIN_MARK, END_MARK)
        .into_iter()
        .chain(list_block_text(text, SUBS_BEGIN_MARK, SUBS_END_MARK))
    {
        if seen.insert(host.clone()) {
            out.push((ip, host));
        }
    }
    out
}

/// The loopback lines every hosts file ships with; they are not user records.
/// The `ip6-*` multicast names are reserved entries, so their address is not
/// checked at all.
fn is_std_localhost(ip: &str, host: &str) -> bool {
    if matches!(
        host,
        "ip6-localnet" | "ip6-mcastprefix" | "ip6-allnodes" | "ip6-allrouters"
    ) {
        return true;
    }
    (ip == "127.0.0.1" || ip == "::1")
        && matches!(host, "localhost" | "ip6-localhost" | "ip6-loopback")
}

/// Records written by someone else (an old hosts module, Systemless Hosts,
/// AdAway or a manual edit): `ip host` lines outside both of our sections.
fn foreign_entries_text(text: &str) -> Vec<(String, String)> {
    let mut inside = false;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line == BEGIN_MARK || line == SUBS_BEGIN_MARK {
            inside = true;
            continue;
        }
        if line == END_MARK || line == SUBS_END_MARK {
            inside = false;
            continue;
        }
        if inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 || !valid_ip(fields[0]) {
            continue;
        }
        for host in fields.iter().skip(1) {
            let host = host.to_lowercase();
            if is_std_localhost(fields[0], &host) || !seen.insert(host.clone()) {
                continue;
            }
            out.push((fields[0].to_string(), host));
        }
    }
    out
}

/// Drops the given hosts from every `ip host…` line outside our sections,
/// keeping the rest of the line untouched. Lines left without hosts disappear.
///
/// Records between the markers are never touched: `adopt` writes them into the
/// managed section first, so stripping them there would undo the very write.
fn strip_hosts_from_text(text: &str, hosts: &HashSet<String>) -> String {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == BEGIN_MARK || trimmed == SUBS_BEGIN_MARK {
            inside = true;
            out.push(line.to_string());
            continue;
        }
        if trimmed == END_MARK || trimmed == SUBS_END_MARK {
            inside = false;
            out.push(line.to_string());
            continue;
        }
        if inside || trimmed.is_empty() || trimmed.starts_with('#') {
            out.push(line.to_string());
            continue;
        }
        let fields: Vec<&str> = trimmed.split_whitespace().collect();
        if fields.len() < 2 {
            out.push(line.to_string());
            continue;
        }
        let kept: Vec<&str> = fields
            .iter()
            .skip(1)
            .filter(|field| !hosts.contains(&field.to_lowercase()))
            .copied()
            .collect();
        if kept.len() == fields.len() - 1 {
            out.push(line.to_string());
        } else if !kept.is_empty() {
            out.push(format!("{} {}", fields[0], kept.join(" ")));
        }
    }
    let mut data = out.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    data
}

fn write_blocks(
    env: &Env,
    file: &Path,
    manual: &[(String, String)],
    subs: &[String],
) -> Result<()> {
    let text = sys::read_to_string(file).unwrap_or_default();
    let mut out = Vec::new();
    let mut skip = false;
    for line in text.lines() {
        if line == BEGIN_MARK || line == SUBS_BEGIN_MARK {
            skip = true;
            continue;
        }
        if line == END_MARK || line == SUBS_END_MARK {
            skip = false;
            continue;
        }
        if !skip {
            out.push(line.to_string());
        }
    }
    if !manual.is_empty() {
        out.push(BEGIN_MARK.to_string());
        let mut seen = HashSet::new();
        for (ip, host) in manual {
            if seen.insert(host.to_lowercase()) {
                out.push(format!("{ip} {host}"));
            }
        }
        out.push(END_MARK.to_string());
    }
    if !subs.is_empty() {
        out.push(SUBS_BEGIN_MARK.to_string());
        let manual_hosts: HashSet<String> =
            manual.iter().map(|(_, host)| host.to_lowercase()).collect();
        let mut emitted = HashSet::new();
        for host in subs {
            let host = host.to_lowercase();
            if manual_hosts.contains(&host) || !emitted.insert(host.clone()) {
                continue;
            }
            out.push(format!("0.0.0.0 {host}"));
        }
        out.push(SUBS_END_MARK.to_string());
    }
    let mut data = out.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    sys::write_in_place(file, data.as_bytes())?;
    sys::set_mode(file, 0o644);
    let _ = env;
    Ok(())
}

fn write_entries(env: &Env, file: &Path, manual: &[(String, String)]) -> Result<()> {
    let subs: Vec<String> = list_subs(file).into_iter().map(|(_, host)| host).collect();
    write_blocks(env, file, manual, &subs)
}

fn append_line_atomic(path: &Path, line: &str) {
    let mut text = sys::read_to_string(path).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(line);
    text.push('\n');
    let _ = sys::write_atomic(path, text.as_bytes());
}

fn exclude_add(env: &Env, domain: &str) {
    env.init_conf();
    let exists = sys::read_to_string(&env.exclude_file)
        .map(|text| text.lines().any(|line| line == domain))
        .unwrap_or(false);
    if !exists {
        append_line_atomic(&env.exclude_file, domain);
    }
}

fn cmd_exclude_list(env: &Env) -> Result<i32> {
    for line in sys::read_to_string(&env.exclude_file)
        .unwrap_or_default()
        .lines()
    {
        let line = line.trim();
        if !line.is_empty() {
            println!("{line}");
        }
    }
    Ok(0)
}

fn cmd_exclude_remove(env: &Env, raw: &str) -> Result<i32> {
    if raw.is_empty() {
        bail!("введите домен");
    }
    let domain = normalize_domain(raw);
    let text = sys::read_to_string(&env.exclude_file).unwrap_or_default();
    // Only real domains belong to the exclusions, but older versions could
    // store a one-label host there; such a line must stay removable so the
    // leftovers can be cleaned up from the UI.
    let present = !domain.is_empty() && text.lines().any(|line| line.trim() == domain);
    if !valid_domain(&domain) && !present {
        bail!("некорректный домен: {raw}");
    }
    let kept: Vec<&str> = text.lines().filter(|line| line.trim() != domain).collect();
    let mut data = kept.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    sys::write_atomic(&env.exclude_file, data.as_bytes())?;
    println!("ok");
    Ok(0)
}

fn block_lines(file: &Path) -> Vec<String> {
    let Some(text) = sys::read_to_string(file) else {
        return Vec::new();
    };
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line == BEGIN_MARK || line == SUBS_BEGIN_MARK {
            inside = true;
            out.push(line.to_string());
            continue;
        }
        if line == END_MARK || line == SUBS_END_MARK {
            inside = false;
            out.push(line.to_string());
            continue;
        }
        if inside {
            out.push(line.to_string());
        }
    }
    out
}

fn cmd_pause(env: &Env) -> Result<i32> {
    let target = target_or_create(env)?;
    if env.pause_flag.is_file() {
        println!("already");
        return Ok(0);
    }
    env.init_conf();
    let lines = block_lines(&target);
    let mut data = lines.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    sys::write_atomic(&env.pause_file, data.as_bytes())?;
    // Raise the flag before stripping the target: if the strip fails, the
    // blocks are still in the snapshot and the UI keeps showing them.
    sys::write_atomic(&env.pause_flag, b"")?;
    sys::set_mode(&env.pause_flag, 0o600);
    sys::set_mode(&env.pause_file, 0o600);

    let text = sys::read_to_string(&target).unwrap_or_default();
    let mut out = Vec::new();
    let mut skip = false;
    for line in text.lines() {
        if line == BEGIN_MARK || line == SUBS_BEGIN_MARK {
            skip = true;
            continue;
        }
        if line == END_MARK || line == SUBS_END_MARK {
            skip = false;
            continue;
        }
        if !skip {
            out.push(line.to_string());
        }
    }
    let mut data = out.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    if let Err(error) = sys::write_in_place(&target, data.as_bytes()) {
        // The blocks are still in the file, so this is not a pause. Keep the
        // snapshot (harmless) and drop the flag.
        let _ = fs::remove_file(&env.pause_flag);
        return Err(error).with_context(|| format!("не удалось обновить {}", target.display()));
    }
    println!("ok");
    Ok(0)
}

fn cmd_resume(env: &Env) -> Result<i32> {
    if !env.pause_flag.is_file() {
        println!("not-paused");
        return Ok(0);
    }
    let manual = list_entries(&env.pause_file);
    let subs: Vec<String> = list_subs(&env.pause_file)
        .into_iter()
        .map(|(_, host)| host)
        .collect();
    if manual.is_empty() && subs.is_empty() {
        // The pause snapshot is gone: only drop the flag, keep the blocks
        // that are already in the target file.
        let _ = fs::remove_file(&env.pause_flag);
        let _ = fs::remove_file(&env.pause_file);
        println!("ok");
        return Ok(0);
    }
    let target = target_or_create(env)?;
    write_blocks(env, &target, &manual, &subs)?;
    let _ = fs::remove_file(&env.pause_flag);
    let _ = fs::remove_file(&env.pause_file);
    println!("ok");
    Ok(0)
}

fn cmd_uninstall(env: &Env) -> Result<i32> {
    let target = find_existing_target(env);
    if env.pause_flag.is_file() {
        // While paused the marker sections already live in paused.blocks, so
        // the live file has nothing left to remove.
        let _ = fs::remove_file(&env.pause_flag);
        let _ = fs::remove_file(&env.pause_file);
    } else if let Some(target) = &target {
        if target.is_file() {
            write_blocks(env, target, &[], &[])?;
        }
    }
    if let Some(target) = &target {
        if module_is_ours(target) {
            if let Some(dir) = module_dir_of(target) {
                // The manager removes the module on the next reboot.
                let _ = sys::write_atomic(&dir.join("remove"), b"");
            }
        }
    }
    println!("ok");
    Ok(0)
}

fn subs_conf_init(env: &Env) {
    env.init_conf();
    if !env.subs_conf.exists() {
        let _ = sys::write_atomic(&env.subs_conf, b"");
    }
}

fn subs_cache_section(env: &Env, url: &str) -> Vec<String> {
    let Some(text) = sys::read_to_string(&env.subs_cache) else {
        return Vec::new();
    };
    let marker = format!("#URL {url}");
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line == marker {
            inside = true;
            continue;
        }
        if line.starts_with("#URL ") {
            inside = false;
        }
        if inside && !line.trim().is_empty() {
            out.push(line.to_string());
        }
    }
    out
}

fn subs_extract_domains(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("||") {
            let host = rest.split(['^', '/']).next().unwrap_or("").to_lowercase();
            if valid_subs_domain(&host) {
                out.push(host);
            }
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let Some(first) = fields.first() else {
            continue;
        };
        // Only a real address makes this a hosts line. A hex-looking domain
        // such as `dead.beef` must not swallow the rest of the line.
        if fields.len() > 1 && valid_ip(first) {
            for host in fields.iter().skip(1) {
                let host = host.to_lowercase();
                if valid_subs_domain(&host) {
                    out.push(host);
                }
            }
            continue;
        }
        let host = first.to_lowercase();
        if valid_subs_domain(&host) {
            out.push(host);
        }
    }
    out
}

/// Subscription URLs from `subs.conf`, the single place that decides how the
/// file is parsed: surrounding spaces are trimmed and `#` lines are comments.
/// `subs-list`, `status`, `subs-update` and `subs_rebuild` must all agree, or a
/// URL with a trailing space would never match its cache marker.
fn subs_urls(env: &Env) -> Vec<String> {
    sys::read_to_string(&env.subs_conf)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn make_tmpdir(env: &Env) -> Option<PathBuf> {
    env.init_conf();
    let dir = env.conf_dir.join(format!(
        "tmp.{}.{}",
        std::process::id(),
        sys::unix_seconds()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn http_get(url: &str, out: &Path) -> bool {
    const MAX_DOWNLOAD: u64 = 64 * 1024 * 1024;
    if let Some(path) = url.strip_prefix("file://") {
        let Ok(data) = fs::read(path) else {
            return false;
        };
        if data.len() as u64 > MAX_DOWNLOAD {
            return false;
        }
        return sys::write_atomic(out, &data).is_ok();
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build();
    let Ok(response) = agent.get(url).call() else {
        return false;
    };
    let mut reader = response.into_reader().take(MAX_DOWNLOAD + 1);
    let mut data = Vec::new();
    if reader.read_to_end(&mut data).is_err() {
        return false;
    }
    if data.len() as u64 > MAX_DOWNLOAD {
        return false;
    }
    sys::write_atomic(out, &data).is_ok()
}

fn subs_fetch_one(env: &Env, url: &str) -> bool {
    let Some(tmp) = make_tmpdir(env) else {
        return false;
    };
    let raw = tmp.join("raw");
    if !http_get(url, &raw) {
        let _ = fs::remove_dir_all(&tmp);
        return false;
    }
    let text = sys::read_to_string(&raw).unwrap_or_default();
    let domains: BTreeSet<String> = subs_extract_domains(&text).into_iter().collect();
    if domains.is_empty() {
        let _ = fs::remove_dir_all(&tmp);
        return false;
    }
    let existing = sys::read_to_string(&env.subs_cache).unwrap_or_default();
    let marker = format!("#URL {url}");
    let mut out = Vec::new();
    let mut skip = false;
    for line in existing.lines() {
        if line == marker {
            skip = true;
            continue;
        }
        if line.starts_with("#URL ") {
            skip = false;
        }
        if !skip {
            out.push(line.to_string());
        }
    }
    out.push(marker);
    out.extend(domains);
    let mut data = out.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    let _ = sys::write_atomic(&env.subs_cache, data.as_bytes());
    let _ = fs::remove_dir_all(&tmp);
    true
}

fn subs_rebuild(env: &Env) -> Result<()> {
    let target = active_blocks_file(env)?;
    let manual = list_entries(&target);
    let mut subs = BTreeSet::new();
    for url in subs_urls(env) {
        for domain in subs_cache_section(env, &url) {
            subs.insert(domain);
        }
    }
    let mut subs: Vec<String> = subs.into_iter().collect();
    if let Some(text) = sys::read_to_string(&env.exclude_file) {
        let excluded: HashSet<String> = text
            .lines()
            .map(|line| line.trim().to_lowercase())
            .filter(|line| !line.is_empty())
            .collect();
        if !excluded.is_empty() {
            subs.retain(|host| !is_excluded(host, &excluded));
        }
    }
    write_blocks(env, &target, &manual, &subs)
}

/// An excluded domain also drops all of its subdomains, so `example.com`
/// hides `www.example.com` but never `notexample.com`.
fn is_excluded(host: &str, excluded: &HashSet<String>) -> bool {
    let host = host.to_lowercase();
    if excluded.contains(&host) {
        return true;
    }
    let mut rest = host.as_str();
    while let Some((_, tail)) = rest.split_once('.') {
        rest = tail;
        if excluded.contains(rest) {
            return true;
        }
    }
    false
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for ch in input.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '=' {
            break;
        }
        let value = match ch {
            'A'..='Z' => ch as u32 - 65,
            'a'..='z' => ch as u32 - 97 + 26,
            '0'..='9' => ch as u32 - 48 + 52,
            '+' => 62,
            '/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn json_unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('b') => out.push('\u{0008}'),
            Some('f') => out.push('\u{000c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let mut hex = String::new();
                for _ in 0..4 {
                    if let Some(next) = chars.next() {
                        hex.push(next);
                    }
                }
                if hex.len() == 4 {
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(decoded) = char::from_u32(code) {
                            out.push(decoded);
                        }
                    }
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Finds a key at the top level of a JSON object, skipping nested objects,
/// arrays and strings. This avoids matching `"version"` inside a changelog.
fn json_top_level_value_text(text: &str, key: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut depth = 0i32;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let start = index + 1;
                let mut end = start;
                let mut escaped = false;
                while end < bytes.len() {
                    if escaped {
                        escaped = false;
                    } else if bytes[end] == b'\\' {
                        escaped = true;
                    } else if bytes[end] == b'"' {
                        break;
                    }
                    end += 1;
                }
                if end >= bytes.len() {
                    return None;
                }
                let token = &text[start..end];
                let mut after = end + 1;
                while after < bytes.len() && bytes[after].is_ascii_whitespace() {
                    after += 1;
                }
                if depth == 1 && token == key && after < bytes.len() && bytes[after] == b':' {
                    let mut value = after + 1;
                    while value < bytes.len() && bytes[value].is_ascii_whitespace() {
                        value += 1;
                    }
                    if value >= bytes.len() {
                        return None;
                    }
                    if bytes[value] == b'"' {
                        let value_start = value + 1;
                        let mut value_end = value_start;
                        let mut value_escaped = false;
                        while value_end < bytes.len() {
                            if value_escaped {
                                value_escaped = false;
                            } else if bytes[value_end] == b'\\' {
                                value_escaped = true;
                            } else if bytes[value_end] == b'"' {
                                break;
                            }
                            value_end += 1;
                        }
                        if value_end >= bytes.len() {
                            return None;
                        }
                        return Some(json_unescape(&text[value_start..value_end]));
                    }
                    let value_start = value;
                    let mut value_end = value;
                    while value_end < bytes.len()
                        && (bytes[value_end] == b'-' || bytes[value_end].is_ascii_digit())
                    {
                        value_end += 1;
                    }
                    if value_end == value_start {
                        return None;
                    }
                    return Some(text[value_start..value_end].to_string());
                }
                index = end + 1;
            }
            b'{' | b'[' => {
                depth += 1;
                index += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                index += 1;
            }
            _ => index += 1,
        }
    }
    None
}

fn json_top_level_value(file: &Path, key: &str) -> Option<String> {
    let text = sys::read_to_string(file)?;
    json_top_level_value_text(&text, key)
}

fn json_field(file: &Path, key: &str) -> String {
    json_top_level_value(file, key).unwrap_or_default()
}

fn json_num(file: &Path, key: &str) -> u64 {
    json_top_level_value(file, key)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

fn is_block_ip(ip: &str) -> bool {
    ip == "0.0.0.0" || ip == "::"
}

#[derive(Clone, Copy)]
struct LiveStats {
    live: bool,
    blocked: usize,
    mapped: usize,
    subs_domains: usize,
    foreign: usize,
}

fn file_sig(path: &Path) -> String {
    match fs::metadata(path) {
        Ok(meta) => {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            format!("{}:{}", mtime, meta.len())
        }
        Err(_) => "-".to_string(),
    }
}

/// Cache key for the expensive part of `status`: the target/sys hosts contents
/// and the pause snapshot. Any edit changes a size or mtime and invalidates it.
fn live_cache_key(env: &Env, target: Option<&PathBuf>, paused: bool) -> String {
    format!(
        "v2|{}|{}|{}|{}|{}",
        target
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        target
            .map(|path| file_sig(path))
            .unwrap_or_else(|| "-".to_string()),
        file_sig(&env.sys_hosts),
        u8::from(paused),
        file_sig(&env.pause_file)
    )
}

fn read_live_cache(env: &Env, key: &str) -> Option<LiveStats> {
    let text = sys::read_to_string(&env.live_cache)?;
    let mut lines = text.lines();
    if lines.next()? != key {
        return None;
    }
    let mut stats = LiveStats {
        live: false,
        blocked: 0,
        mapped: 0,
        subs_domains: 0,
        foreign: 0,
    };
    let mut seen_live = false;
    for line in lines {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        match name {
            "live" => {
                stats.live = value == "1";
                seen_live = true;
            }
            "blocked" => stats.blocked = value.parse().ok()?,
            "mapped" => stats.mapped = value.parse().ok()?,
            "subs_domains" => stats.subs_domains = value.parse().ok()?,
            "foreign" => stats.foreign = value.parse().ok()?,
            _ => {}
        }
    }
    seen_live.then_some(stats)
}

fn write_live_cache(env: &Env, key: &str, stats: &LiveStats) {
    env.init_conf();
    let text = format!(
        "{key}\nlive={}\nblocked={}\nmapped={}\nsubs_domains={}\nforeign={}\n",
        u8::from(stats.live),
        stats.blocked,
        stats.mapped,
        stats.subs_domains,
        stats.foreign
    );
    let _ = sys::write_atomic(&env.live_cache, text.as_bytes());
}

fn compute_live_stats(env: &Env, target: Option<&PathBuf>, paused: bool) -> LiveStats {
    let target_bytes = target.and_then(|path| fs::read(path).ok());
    let active_text = if paused && env.pause_file.is_file() {
        sys::read_to_string(&env.pause_file).unwrap_or_default()
    } else {
        target_bytes
            .as_ref()
            .map(|data| String::from_utf8_lossy(data).into_owned())
            .unwrap_or_default()
    };
    let mut blocked = 0;
    let mut mapped = 0;
    for (ip, _) in list_entries_all_text(&active_text) {
        if is_block_ip(&ip) {
            blocked += 1;
        } else {
            mapped += 1;
        }
    }
    let live = match target {
        Some(path) if *path == env.sys_hosts => true,
        Some(_) => match (&target_bytes, fs::read(&env.sys_hosts).ok()) {
            (Some(left), Some(right)) => left == &right,
            _ => false,
        },
        None => false,
    };
    let subs_domains = list_block_text(&active_text, SUBS_BEGIN_MARK, SUBS_END_MARK).len();
    // Foreign records always live in the real hosts file, never in the pause
    // snapshot, so count them from the target even while paused.
    let foreign = target_bytes
        .as_ref()
        .map(|data| foreign_entries_text(&String::from_utf8_lossy(data)).len())
        .unwrap_or(0);
    LiveStats {
        live,
        blocked,
        mapped,
        subs_domains,
        foreign,
    }
}

fn cmd_status(env: &Env) -> Result<i32> {
    let target = find_existing_target(env);
    let exists = target.as_ref().is_some_and(|path| path.is_file());
    let paused = env.pause_flag.is_file();
    if let Some(path) = &target {
        cache_target(env, path);
    }
    let key = live_cache_key(env, target.as_ref(), paused);
    let stats = match read_live_cache(env, &key) {
        Some(stats) => stats,
        None => {
            let stats = compute_live_stats(env, target.as_ref(), paused);
            write_live_cache(env, &key, &stats);
            stats
        }
    };
    let disabled = target
        .as_ref()
        .and_then(|path| module_dir_of(path))
        .map(|dir| dir.join("disable").is_file())
        .unwrap_or(false);
    let mut provider = "custom".to_string();
    if let Some(path) = &target {
        if let Ok(rest) = path.strip_prefix(&env.modules_dir) {
            if let Some(first) = rest.components().next() {
                let name = first.as_os_str().to_string_lossy().into_owned();
                if !name.is_empty() {
                    provider = if name == "hosts" {
                        "magisk".to_string()
                    } else {
                        name
                    };
                }
            }
        }
    }
    let version = sys::module_version();
    let subs = subs_urls(env).len();
    let path = json_escape(
        &target
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
    );
    let provider = json_escape(&provider);
    let version = json_escape(&version);
    println!(
        "{{\"ok\":true,\"path\":\"{path}\",\"exists\":{},\"live\":{},\"disabled\":{},\"blocked\":{},\"mapped\":{},\"provider\":\"{provider}\",\"version\":\"{version}\",\"paused\":{},\"subs\":{},\"subs_domains\":{},\"foreign\":{}}}",
        u8::from(exists),
        u8::from(stats.live),
        u8::from(disabled),
        stats.blocked,
        stats.mapped,
        u8::from(paused),
        subs,
        stats.subs_domains,
        stats.foreign
    );
    Ok(0)
}

fn cmd_list(env: &Env) -> Result<i32> {
    let mut target = find_existing_target(env);
    if env.pause_flag.is_file() && env.pause_file.is_file() {
        target = Some(env.pause_file.clone());
    }
    let Some(target) = target else {
        return Ok(0);
    };
    if !target.is_file() {
        return Ok(0);
    }
    for (ip, host) in list_entries(&target) {
        if is_block_ip(&ip) {
            println!("B\t{ip}\t{host}");
        } else {
            println!("M\t{ip}\t{host}");
        }
    }
    Ok(0)
}

fn cmd_list_all(env: &Env) -> Result<i32> {
    let Some(target) = find_existing_target(env) else {
        return Ok(0);
    };
    if !target.is_file() {
        return Ok(0);
    }
    let text = sys::read_to_string(&target).unwrap_or_default();
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 {
            continue;
        }
        for host in fields.iter().skip(1) {
            println!("{}\t{}", fields[0], host.to_lowercase());
        }
    }
    Ok(0)
}

fn cmd_add_block(env: &Env, raw: &str) -> Result<i32> {
    if raw.is_empty() {
        bail!("введите домен");
    }
    let domain = normalize_domain(raw);
    if !valid_domain(&domain) {
        bail!("некорректный домен: {raw}");
    }
    exclude_add(env, &domain);
    let target = active_blocks_file(env)?;
    let mut entries = list_entries(&target);
    entries.retain(|(_, host)| host != &domain);
    entries.push(("0.0.0.0".to_string(), domain));
    write_entries(env, &target, &entries)?;
    println!("ok");
    Ok(0)
}

fn cmd_add_block_subs(env: &Env, raw: &str) -> Result<i32> {
    if raw.is_empty() {
        bail!("введите домен");
    }
    let domain = normalize_domain(raw);
    if !valid_domain(&domain) {
        bail!("некорректный домен: {raw}");
    }
    exclude_add(env, &domain);
    let target = active_blocks_file(env)?;
    let mut add = HashSet::new();
    add.insert(domain.clone());
    for prefix in SUBDOMAIN_PREFIXES {
        add.insert(format!("{prefix}.{domain}"));
    }
    let mut entries = list_entries(&target);
    entries.retain(|(_, host)| !add.contains(host));
    entries.push(("0.0.0.0".to_string(), domain.clone()));
    for prefix in SUBDOMAIN_PREFIXES {
        entries.push(("0.0.0.0".to_string(), format!("{prefix}.{domain}")));
    }
    write_entries(env, &target, &entries)?;
    println!("ok");
    Ok(0)
}

fn cmd_add_map(env: &Env, ip: &str, raw: &str) -> Result<i32> {
    if !valid_ip(ip) {
        bail!("некорректный IP: {ip}");
    }
    let domain = normalize_domain(raw);
    if !valid_domain(&domain) {
        bail!("некорректный домен: {raw}");
    }
    exclude_add(env, &domain);
    let target = active_blocks_file(env)?;
    let mut entries = list_entries(&target);
    entries.retain(|(_, host)| host != &domain);
    entries.push((ip.to_string(), domain));
    write_entries(env, &target, &entries)?;
    println!("ok");
    Ok(0)
}

fn cmd_remove(env: &Env, raw: &str) -> Result<i32> {
    let domain = normalize_domain(raw);
    let valid = valid_domain(&domain);
    if !valid && !managed_hosts(env).contains(&domain) {
        bail!("некорректный домен: {raw}");
    }
    if valid {
        // A subscription can only bring back a real domain, so a one-label
        // host imported by `adopt` needs no exclusion.
        exclude_add(env, &domain);
    }
    let target = active_blocks_file(env)?;
    let mut entries = list_entries(&target);
    entries.retain(|(_, host)| host != &domain);
    write_entries(env, &target, &entries)?;
    println!("ok");
    Ok(0)
}

fn cmd_remove_domain(env: &Env, raw: &str) -> Result<i32> {
    if raw.is_empty() {
        bail!("введите домен");
    }
    let domain = normalize_domain(raw);
    let valid = valid_domain(&domain);
    // Removing is safe for any recorded host: `adopt` can import one-label
    // names from other modules, and the file must stay editable afterwards.
    if !valid {
        let present = active_file_if_any(env)
            .and_then(|path| sys::read_to_string(&path))
            .map(|text| file_has_host(&text, &domain))
            .unwrap_or(false);
        if !present {
            bail!("некорректный домен: {raw}");
        }
    } else {
        exclude_add(env, &domain);
    }
    let target = active_blocks_file(env)?;
    let text = sys::read_to_string(&target).unwrap_or_default();
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
            out.push(line.to_string());
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 {
            out.push(line.to_string());
            continue;
        }
        let found = fields
            .iter()
            .skip(1)
            .any(|field| field.to_lowercase() == domain);
        if !found {
            out.push(line.to_string());
            continue;
        }
        let kept: Vec<&str> = fields
            .iter()
            .skip(1)
            .filter(|field| field.to_lowercase() != domain)
            .copied()
            .collect();
        if !kept.is_empty() {
            out.push(format!("{} {}", fields[0], kept.join(" ")));
        }
    }
    let mut data = out.join("\n");
    if !data.is_empty() {
        data.push('\n');
    }
    sys::write_in_place(&target, data.as_bytes())?;
    sys::set_mode(&target, 0o644);
    println!("ok");
    Ok(0)
}

fn cmd_clear(env: &Env, mode: &str) -> Result<i32> {
    let target = active_blocks_file(env)?;
    match mode {
        "block" => {
            let mut entries = list_entries(&target);
            entries.retain(|(ip, _)| !is_block_ip(ip));
            write_entries(env, &target, &entries)?;
        }
        "map" => {
            let mut entries = list_entries(&target);
            entries.retain(|(ip, _)| is_block_ip(ip));
            write_entries(env, &target, &entries)?;
        }
        "all" => {
            write_blocks(env, &target, &[], &[])?;
        }
        _ => bail!("clear block|map|all"),
    }
    println!("ok");
    Ok(0)
}

fn cmd_import(env: &Env, kind: &str, payload: &str) -> Result<i32> {
    if kind != "block" && kind != "map" {
        bail!("import block|map <base64>");
    }
    if payload.is_empty() {
        bail!("пустой список");
    }
    let Some(bytes) = base64_decode(payload) else {
        bail!("не удалось декодировать список");
    };
    let text = String::from_utf8_lossy(&bytes);
    let target = active_blocks_file(env)?;
    let mut entries = list_entries(&target);
    let mut seen: HashSet<String> = entries.iter().map(|(_, host)| host.clone()).collect();
    let mut added = 0;
    let mut skipped = 0;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if kind == "block" {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            // Accept "domain", "ip domain" and "ip host1 host2" lines.
            let first_is_ip = tokens.first().map(|token| valid_ip(token)).unwrap_or(false);
            let hosts: &[&str] = if first_is_ip {
                &tokens[1..]
            } else {
                &tokens[..]
            };
            if hosts.is_empty() {
                skipped += 1;
                continue;
            }
            for candidate in hosts {
                let host = normalize_domain(candidate);
                if !valid_domain(&host) || seen.contains(&host) {
                    skipped += 1;
                    continue;
                }
                seen.insert(host.clone());
                entries.push(("0.0.0.0".to_string(), host));
                added += 1;
            }
        } else {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let Some(ip) = tokens.first().copied() else {
                skipped += 1;
                continue;
            };
            // "map" takes every host on the line, like "block" does.
            let hosts = &tokens[1..];
            if !valid_ip(ip) || hosts.is_empty() {
                skipped += 1;
                continue;
            }
            for candidate in hosts {
                let host = normalize_domain(candidate);
                if !valid_domain(&host) || seen.contains(&host) {
                    skipped += 1;
                    continue;
                }
                seen.insert(host.clone());
                entries.push((ip.to_string(), host));
                added += 1;
            }
        }
    }
    write_entries(env, &target, &entries)?;
    println!("added={added} skipped={skipped}");
    Ok(0)
}

/// Moves records written by other tools (see `foreign_entries_text`) into our
/// managed section, so `list`/`status` see them and the editor can remove them.
fn cmd_adopt(env: &Env) -> Result<i32> {
    let target = target_or_create(env)?;
    let text = sys::read_to_string(&target).unwrap_or_default();
    let foreign = foreign_entries_text(&text);
    if foreign.is_empty() {
        println!("adopted=0");
        return Ok(0);
    }
    let active = active_blocks_file(env)?;
    let mut entries = list_entries(&active);
    let mut seen: HashSet<String> = entries.iter().map(|(_, host)| host.clone()).collect();
    let mut adopted = 0;
    let mut consumed = HashSet::new();
    for (ip, host) in foreign {
        consumed.insert(host.clone());
        if !seen.insert(host.clone()) {
            continue;
        }
        let ip = if is_block_ip(&ip) {
            "0.0.0.0".to_string()
        } else {
            ip
        };
        // A subscription can only bring back a real domain, so a one-label
        // host imported by `adopt` needs no exclusion (it would also be
        // impossible to drop later through `exclude-remove`).
        if valid_domain(&host) {
            exclude_add(env, &host);
        }
        entries.push((ip, host));
        adopted += 1;
    }
    // Write first, strip second: if the strip fails now, the records are
    // already managed (the banner just stays and a repeat cleans up). Doing it
    // the other way round could lose them between the two steps.
    write_entries(env, &active, &entries)?;
    // Re-read: `write_entries` may have rewritten the target itself (it is the
    // active file unless we are paused), so the text read above is stale.
    let fresh = sys::read_to_string(&target).unwrap_or_default();
    let stripped = strip_hosts_from_text(&fresh, &consumed);
    if stripped != fresh {
        sys::write_in_place(&target, stripped.as_bytes())?;
        sys::set_mode(&target, 0o644);
    }
    subs_rebuild(env)?;
    println!("adopted={adopted}");
    Ok(0)
}

fn cmd_raw(env: &Env) -> Result<i32> {
    let target = target_or_create(env)?;
    let text = sys::read_to_string(&target).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > 5000 {
        for line in &lines[..5000] {
            println!("{line}");
        }
        println!("# ... показаны первые 5000 строк из {}", lines.len());
    } else {
        print!("{text}");
    }
    Ok(0)
}

fn cmd_path(env: &Env) -> Result<i32> {
    println!("{}", target_or_create(env)?.display());
    Ok(0)
}

fn cmd_ensure(env: &Env) -> Result<i32> {
    println!("{}", ensure_target(env)?.display());
    Ok(0)
}

fn cmd_enable(env: &Env) -> Result<i32> {
    let target = match find_existing_target(env) {
        Some(target) => target,
        None => ensure_target(env)?,
    };
    if let Some(dir) = module_dir_of(&target) {
        // `remove` wins over `disable` in every manager, so clearing only the
        // disable flag would still leave the module scheduled for deletion.
        let _ = fs::remove_file(dir.join("disable"));
        let _ = fs::remove_file(dir.join("remove"));
    }
    println!("ok");
    Ok(0)
}

fn cmd_apply(env: &Env) -> Result<i32> {
    // A bind mount replaces the sys hosts contents without touching the
    // target's mtime, so the status cache cannot notice it by itself.
    let _ = fs::remove_file(&env.live_cache);
    let Some(target) = find_existing_target(env) else {
        println!("no-target");
        return Ok(0);
    };
    if !target.is_file() {
        println!("no-target");
        return Ok(0);
    }
    if target == env.sys_hosts
        || matches!(
            (fs::read(&target), fs::read(&env.sys_hosts)),
            (Ok(left), Ok(right)) if left == right
        )
    {
        println!("live");
        return Ok(0);
    }
    if sys::env_string("HOSTS_NO_MOUNT", "0") == "1" {
        println!("reboot");
        return Ok(0);
    }
    let target_text = target.to_string_lossy().into_owned();
    let sys_text = env.sys_hosts.to_string_lossy().into_owned();
    if matches!(
        sys::command_timeout(
            "mount",
            &["-o", "bind", target_text.as_str(), sys_text.as_str()],
            Duration::from_secs(30),
        ),
        Some(output) if output.status.success()
    ) {
        // A runtime bind mount does not always reach app namespaces on
        // KernelSU/APatch; only report "bound" when it is really visible.
        let same = matches!(
            (fs::read(&target), fs::read(&env.sys_hosts)),
            (Ok(left), Ok(right)) if left == right
        );
        println!("{}", if same { "bound" } else { "reboot" });
    } else {
        println!("reboot");
    }
    Ok(0)
}

fn cmd_subs_list(env: &Env) -> Result<i32> {
    for url in subs_urls(env) {
        let count = subs_cache_section(env, &url).len();
        let cached = u8::from(count > 0);
        println!("{url}\t{count}\t{cached}");
    }
    Ok(0)
}

fn cmd_subs_add(env: &Env, raw: &str) -> Result<i32> {
    let url = raw.trim();
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://"))
        || url.chars().any(char::is_whitespace)
    {
        bail!("некорректный URL");
    }
    subs_conf_init(env);
    // A known URL is not a no-op: the UI retries a failed download with the
    // same "add" call, so the fetch always runs.
    if !subs_urls(env).iter().any(|line| line == url) {
        append_line_atomic(&env.subs_conf, url);
    }
    let fetched = subs_fetch_one(env, url);
    subs_rebuild(env)?;
    if !fetched {
        // Keep the URL so the user can retry with "Update subscriptions".
        eprintln!("не удалось загрузить подписку: {url}");
        return Ok(1);
    }
    println!("ok");
    Ok(0)
}

fn cmd_subs_remove(env: &Env, raw: &str) -> Result<i32> {
    let url = raw.trim();
    if url.is_empty() {
        bail!("введите URL");
    }
    if let Some(text) = sys::read_to_string(&env.subs_conf) {
        // Trimmed comparison: `subs_urls` trimmed the URL, so a stored line
        // with a trailing space must still be removable.
        let kept: Vec<&str> = text.lines().filter(|line| line.trim() != url).collect();
        let mut data = kept.join("\n");
        if !data.is_empty() {
            data.push('\n');
        }
        sys::write_atomic(&env.subs_conf, data.as_bytes())?;
    }
    if let Some(text) = sys::read_to_string(&env.subs_cache) {
        let marker = format!("#URL {url}");
        let mut out = Vec::new();
        let mut skip = false;
        for line in text.lines() {
            if line == marker {
                skip = true;
                continue;
            }
            if line.starts_with("#URL ") {
                skip = false;
            }
            if !skip {
                out.push(line.to_string());
            }
        }
        let mut data = out.join("\n");
        if !data.is_empty() {
            data.push('\n');
        }
        sys::write_atomic(&env.subs_cache, data.as_bytes())?;
    }
    subs_rebuild(env)?;
    println!("ok");
    Ok(0)
}

fn cmd_subs_clear(env: &Env) -> Result<i32> {
    let _ = fs::remove_file(&env.subs_conf);
    let _ = fs::remove_file(&env.subs_cache);
    subs_rebuild(env)?;
    println!("ok");
    Ok(0)
}

fn cmd_subs_update(env: &Env) -> Result<i32> {
    let urls: Vec<String> = subs_urls(env);
    let mut updated = 0;
    let mut failed = 0;
    for url in &urls {
        if subs_fetch_one(env, url) {
            updated += 1;
        } else {
            failed += 1;
        }
    }
    subs_rebuild(env)?;
    println!("updated={updated} failed={failed}");
    // Report failure only when every configured URL could not be loaded.
    if !urls.is_empty() && updated == 0 {
        Ok(1)
    } else {
        Ok(0)
    }
}

fn run_installer(program: &str, args: &[&str]) -> Result<String, String> {
    match sys::command_timeout(program, args, Duration::from_secs(120)) {
        Some(output) if output.status.success() => Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string()),
        Some(output) => Err(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )),
        None => Err(String::new()),
    }
}

fn install_zip_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|_| String::new())?;
    if data.len() < 2 || &data[..2] != b"PK" {
        return Err(format!("это не zip: {}", path.display()));
    }
    let file = path.to_string_lossy().into_owned();
    let candidates: Vec<(String, Vec<String>)> = vec![
        (
            "magisk".to_string(),
            vec!["--install-module".to_string(), file.clone()],
        ),
        (
            "/data/adb/magisk/magisk".to_string(),
            vec!["--install-module".to_string(), file.clone()],
        ),
        (
            "ksud".to_string(),
            vec!["module".to_string(), "install".to_string(), file.clone()],
        ),
        (
            "/data/adb/ksud".to_string(),
            vec!["module".to_string(), "install".to_string(), file.clone()],
        ),
        (
            "apd".to_string(),
            vec!["module".to_string(), "install".to_string(), file.clone()],
        ),
        (
            "/data/adb/apd".to_string(),
            vec!["module".to_string(), "install".to_string(), file.clone()],
        ),
    ];
    let mut found = false;
    let mut last_error = String::new();
    for (program, args) in candidates {
        let available = if program.contains('/') {
            sys::is_executable(Path::new(&program))
        } else {
            sys::command_exists(&program)
        };
        if !available {
            continue;
        }
        found = true;
        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
        match run_installer(&program, &args_ref) {
            Ok(output) => return Ok(output),
            Err(error) => last_error = error,
        }
    }
    if !found {
        return Err("не найден установщик модулей (magisk/ksud/apd)".to_string());
    }
    Err(last_error)
}

fn cmd_install_zip(env: &Env, path: &str) -> Result<i32> {
    if path.is_empty() {
        bail!("install-zip <path>");
    }
    let _ = env;
    match install_zip_file(Path::new(path)) {
        Ok(_) => {
            println!("ok");
            Ok(0)
        }
        Err(message) => {
            if message.is_empty() {
                bail!("установка не удалась");
            }
            bail!("{message}");
        }
    }
}

fn cmd_update_action(env: &Env) -> Result<i32> {
    let current_version = sys::module_version();
    let current_code = current_version_code();
    println!("Modules Magisk");
    println!(
        "Установлено: {}\n",
        if current_version.is_empty() {
            "unknown"
        } else {
            &current_version
        }
    );
    let Some(tmp) = make_tmpdir(env) else {
        println!("Не удалось создать временный каталог.");
        return Ok(0);
    };
    println!("Проверяю обновления…");
    let update_json = tmp.join("update.json");
    if !http_get(&env.update_json_url, &update_json) {
        println!("Не удалось проверить обновление (нет сети или загрузчика).");
        println!("Открываю страницу релиза…");
        let _ = sys::command_timeout(
            "am",
            &[
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                env.releases_url.as_str(),
            ],
            Duration::from_secs(15),
        );
        let _ = fs::remove_dir_all(&tmp);
        return Ok(0);
    }
    let new_version = json_field(&update_json, "version");
    let new_code = json_num(&update_json, "versionCode");
    let url = json_field(&update_json, "zipUrl");
    if new_code <= current_code {
        println!(
            "Обновлений нет. Последняя версия: {}",
            if new_version.is_empty() {
                &current_version
            } else {
                &new_version
            }
        );
        let _ = fs::remove_dir_all(&tmp);
        return Ok(0);
    }
    println!("Доступна версия: {new_version}");
    if url.is_empty() {
        println!("В update.json нет zipUrl.");
        let _ = fs::remove_dir_all(&tmp);
        return Ok(0);
    }
    println!("Скачиваю…");
    let zip = tmp.join("update.zip");
    if !http_get(&url, &zip) {
        println!("Не удалось скачать zip.");
        println!("Открываю страницу релиза…");
        let _ = sys::command_timeout(
            "am",
            &[
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                env.releases_url.as_str(),
            ],
            Duration::from_secs(15),
        );
        let _ = fs::remove_dir_all(&tmp);
        return Ok(0);
    }
    let data = fs::read(&zip).unwrap_or_default();
    if data.len() < 2 || &data[..2] != b"PK" {
        println!("Скачанный файл не похож на zip.");
        let _ = fs::remove_dir_all(&tmp);
        return Ok(0);
    }
    println!("Устанавливаю…");
    match install_zip_file(&zip) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            println!("\nГотово: {new_version}. Перезагрузите устройство.");
        }
        Err(output) => {
            println!("Ошибка установки:\n{output}");
            println!("Можно установить вручную: {url}");
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    Ok(0)
}

pub fn run(args: &[String]) -> Result<i32> {
    let env = Env::new();
    let command = args.first().map(String::as_str).unwrap_or("");
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    let arg = |index: usize| rest.get(index).map(String::as_str).unwrap_or("");

    let mutating = matches!(
        command,
        "add"
            | "remove"
            | "remove-domain"
            | "exclude-remove"
            | "clear"
            | "import"
            | "adopt"
            | "pause"
            | "resume"
            | "uninstall"
            | "subs-add"
            | "subs-remove"
            | "subs-clear"
            | "subs-update"
            | "ensure"
            | "enable"
    );
    let _lock = if mutating {
        let tries = sys::env_string("HOSTS_LOCK_TRIES", "25")
            .parse::<u32>()
            .unwrap_or(25);
        match sys::FileLock::acquire(&env.conf_dir.join("hosts.lock"), tries) {
            Ok(lock) => Some(lock),
            Err(_) => {
                eprintln!("busy: another hosts operation is running");
                return Ok(3);
            }
        }
    } else {
        None
    };

    match command {
        "status" => cmd_status(&env),
        "list" => cmd_list(&env),
        "add" => match arg(0) {
            "block" => cmd_add_block(&env, arg(1)),
            "block-subs" => cmd_add_block_subs(&env, arg(1)),
            "map" => cmd_add_map(&env, arg(1), arg(2)),
            _ => bail!("add block|map"),
        },
        "remove" => cmd_remove(&env, arg(0)),
        "remove-domain" => cmd_remove_domain(&env, arg(0)),
        "exclude-list" => cmd_exclude_list(&env),
        "exclude-remove" => cmd_exclude_remove(&env, arg(0)),
        "list-all" => cmd_list_all(&env),
        "clear" => cmd_clear(&env, if rest.is_empty() { "all" } else { arg(0) }),
        "import" => cmd_import(&env, arg(0), arg(1)),
        "adopt" => cmd_adopt(&env),
        "raw" => cmd_raw(&env),
        "path" => cmd_path(&env),
        "ensure" => cmd_ensure(&env),
        "enable" => cmd_enable(&env),
        "apply" => cmd_apply(&env),
        "pause" => cmd_pause(&env),
        "resume" => cmd_resume(&env),
        "uninstall" => cmd_uninstall(&env),
        "subs-list" => cmd_subs_list(&env),
        "subs-add" => cmd_subs_add(&env, arg(0)),
        "subs-remove" => cmd_subs_remove(&env, arg(0)),
        "subs-clear" => cmd_subs_clear(&env),
        "subs-update" => cmd_subs_update(&env),
        "version" => {
            println!("{}", sys::module_version());
            Ok(0)
        }
        "install-zip" => cmd_install_zip(&env, arg(0)),
        "update-action" => cmd_update_action(&env),
        "" | "-h" | "--help" | "help" => {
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
    fn normalizes_urls_wildcards_ports_and_dots() {
        assert_eq!(
            normalize_domain("https://Example.COM:8080/path?q=1"),
            "example.com"
        );
        assert_eq!(normalize_domain("*.Wild.Example.COM"), "wild.example.com");
        assert_eq!(normalize_domain("  A.Example.COM. "), "a.example.com");
    }

    #[test]
    fn validates_domains_and_ips() {
        assert!(valid_domain("ads.example.com"));
        assert!(valid_domain("example.xn--p1ai"));
        assert!(!valid_domain("localhost"));
        assert!(!valid_domain("*.example.com"));
        assert!(!valid_domain("a-.com"));
        assert!(!valid_domain("a..com"));
        assert!(valid_ip("0.0.0.0"));
        assert!(valid_ip("::1"));
        assert!(valid_ip("::"));
        assert!(!valid_ip("999.1.1.1"));
        assert!(!valid_ip("001.2.3.4"));
        assert!(!valid_ip("1.2.3.04"));
        assert!(!valid_ip(":::1"));
    }

    #[test]
    fn decodes_base64_import_payloads() {
        assert_eq!(base64_decode("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(base64_decode("!!!"), None);
    }

    #[test]
    fn extracts_subscription_domains() {
        let text = "# list\n0.0.0.0 ads.sub.example\n||tracker.sub.example^\nplain.sub.example\nnot a domain\n";
        assert_eq!(
            subs_extract_domains(text),
            vec![
                "ads.sub.example".to_string(),
                "tracker.sub.example".to_string(),
                "plain.sub.example".to_string()
            ]
        );
    }

    #[test]
    fn extracts_hex_looking_domains_from_subscriptions() {
        // "dead.beef" and "faced.example" look like addresses character-wise;
        // only a real IP makes a line a hosts line.
        let text = "dead.beef\nfaced.example CNAME .\n1.2.3.4 cdn.example\n";
        assert_eq!(
            subs_extract_domains(text),
            vec![
                "dead.beef".to_string(),
                "faced.example".to_string(),
                "cdn.example".to_string()
            ]
        );
    }

    #[test]
    fn counts_foreign_records_outside_markers() {
        let text = "\
127.0.0.1 localhost
::1 localhost ip6-localhost ip6-loopback
ff02::1 ip6-allnodes
ff02::2 ip6-allrouters
ff00::0 ip6-mcastprefix
fe80::1 ip6-localnet
# >>> modules_magisk >>>
0.0.0.0 managed.example
# <<< modules_magisk <<<
10.0.0.1 nas.example nas2.example
# 0.0.0.0 commented.example
0.0.0.0 old.example
0.0.0.0 old.example
";
        let foreign = foreign_entries_text(text);
        assert_eq!(
            foreign,
            vec![
                ("10.0.0.1".to_string(), "nas.example".to_string()),
                ("10.0.0.1".to_string(), "nas2.example".to_string()),
                ("0.0.0.0".to_string(), "old.example".to_string())
            ]
        );
    }

    #[test]
    fn strips_adopted_hosts_and_keeps_the_rest() {
        let text = "127.0.0.1 localhost\n10.0.0.1 a.example b.example\n10.0.0.2 c.example\n";
        let hosts: HashSet<String> = ["a.example".to_string(), "c.example".to_string()]
            .into_iter()
            .collect();
        assert_eq!(
            strip_hosts_from_text(text, &hosts),
            "127.0.0.1 localhost\n10.0.0.1 b.example\n"
        );
    }

    #[test]
    fn strip_never_touches_managed_sections() {
        // `adopt` writes the records into the sections first and strips the
        // foreign lines second, so the sections must survive untouched.
        let text = "\
127.0.0.1 localhost
# >>> modules_magisk >>>
0.0.0.0 a.example
10.0.0.1 b.example
# <<< modules_magisk <<<
# >>> modules_magisk subs >>>
0.0.0.0 c.example
# <<< modules_magisk subs <<<
10.0.0.1 a.example b.example c.example
";
        let hosts: HashSet<String> = ["a.example".to_string(), "b.example".to_string()]
            .into_iter()
            .chain(["c.example".to_string()])
            .collect();
        assert_eq!(
            strip_hosts_from_text(text, &hosts),
            "\
127.0.0.1 localhost
# >>> modules_magisk >>>
0.0.0.0 a.example
10.0.0.1 b.example
# <<< modules_magisk <<<
# >>> modules_magisk subs >>>
0.0.0.0 c.example
# <<< modules_magisk subs <<<
"
        );
    }

    #[test]
    fn escapes_json_strings() {
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }

    #[test]
    fn reads_top_level_json_keys_only() {
        let text = "{\"meta\":{\"version\":\"nested\"},\"changelog\":\"x \\\"version\\\": \\\"bad\\\"\",\"version\":\"v9\",\"versionCode\":30000}";
        assert_eq!(
            json_top_level_value_text(text, "version"),
            Some("v9".to_string())
        );
        assert_eq!(
            json_top_level_value_text(text, "versionCode"),
            Some("30000".to_string())
        );
    }

    #[test]
    fn unescapes_json_string_values() {
        let text = r#"{"zipUrl":"https:\/\/example.com\/a\u002Db","quoted":"a\"b\\c"}"#;
        assert_eq!(
            json_top_level_value_text(text, "zipUrl"),
            Some("https://example.com/a-b".to_string())
        );
        assert_eq!(
            json_top_level_value_text(text, "quoted"),
            Some("a\"b\\c".to_string())
        );
    }
}
