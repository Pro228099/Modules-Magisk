//! Shared filesystem, process and Android helpers.
//!
//! Every helper is best-effort: callers decide whether a failure is fatal.
//! Nothing here panics or unwraps.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{SystemTime, UNIX_EPOCH};

/// Root for all module state, shared with the shell backend.
pub const DATA_ROOT: &str = "/data/adb/modules_magisk";
/// Where Magisk/KernelSU/APatch modules are mounted.
pub const MODULES_DIR: &str = "/data/adb/modules";

pub fn env_path(key: &str, default: impl AsRef<Path>) -> PathBuf {
    match std::env::var_os(key) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => default.as_ref().to_path_buf(),
    }
}

pub fn env_string(key: &str, default: &str) -> String {
    match std::env::var(key) {
        Ok(value) if !value.is_empty() => value,
        _ => default.to_string(),
    }
}

pub fn wants_help(args: &[String]) -> bool {
    args.iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help" | "help"))
}

pub fn read_to_string(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn read_trim(path: &Path) -> Option<String> {
    read_to_string(path).map(|value| value.trim().to_string())
}

pub fn read_first_line(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 4096];
    let n = file.read(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    text.lines()
        .next()
        .map(|line| line.trim_end_matches('\r').to_string())
}

/// Writes `data` by truncating the existing file, never by rename/unlink.
///
/// The systemless hosts bind-mount follows the inode, so replacing the file
/// would hide the update until reboot.
pub fn write_in_place(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(data)?;
    file.flush()
}

pub fn append_line(path: &Path, line: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    if !line.ends_with('\n') {
        file.write_all(b"\n")?;
    }
    file.flush()
}

pub fn set_mode(path: &Path, mode: u32) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

pub fn ensure_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    set_mode(path, 0o700);
    Ok(())
}

/// Appends a timestamped line and trims the log to the last 32 KiB once it
/// grows past 64 KiB (matches the shell backend).
pub fn log_line(path: &Path, message: &str) {
    if path.as_os_str().is_empty() {
        return;
    }
    let line = format!("{} {}\n", timestamp(), message);
    let _ = append_line(path, &line);
    rotate_log(path, 65_536, 32_768);
}

fn rotate_log(path: &Path, max_bytes: u64, keep_bytes: u64) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() <= max_bytes {
        return;
    }
    let Ok(data) = fs::read(path) else {
        return;
    };
    let start = data.len().saturating_sub(keep_bytes as usize);
    let _ = write_in_place(path, &data[start..]);
}

pub fn tail_lines(path: &Path, count: usize) -> String {
    let Some(data) = read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = data.lines().collect();
    let start = lines.len().saturating_sub(count);
    let mut out = lines[start..].join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Local time formatted as the shell backend's `date '+%Y-%m-%d %H:%M:%S'`.
pub fn timestamp() -> String {
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as libc::time_t,
        Err(_) => 0,
    };
    // SAFETY: `tm` is a plain C struct fully initialized by `localtime_r`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::localtime_r(&now, &mut tm) };
    if ok.is_null() {
        return now.to_string();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

pub struct LocalTime {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub weekday: i32,
}

/// Local time parts. `weekday` follows `tm_wday` (0 = Sunday).
pub fn local_time() -> Option<LocalTime> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as libc::time_t;
    // SAFETY: `tm` is a plain C struct fully initialized by `localtime_r`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::localtime_r(&now, &mut tm) };
    if ok.is_null() {
        return None;
    }
    Some(LocalTime {
        year: tm.tm_year + 1900,
        month: tm.tm_mon + 1,
        day: tm.tm_mday,
        hour: tm.tm_hour,
        minute: tm.tm_min,
        second: tm.tm_sec,
        weekday: tm.tm_wday,
    })
}

pub fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Runs a program and returns its output, or `None` if it cannot be spawned.
pub fn command(program: &str, args: &[&str]) -> Option<Output> {
    std::process::Command::new(program).args(args).output().ok()
}

pub fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let output = command(program, args)?;
    if !output.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string(),
    )
}

pub fn is_executable(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(meta) => meta.is_file() && meta.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

pub fn command_exists(program: &str) -> bool {
    if program.is_empty() || program.contains('/') {
        return is_executable(Path::new(program));
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| is_executable(&dir.join(program)))
}

/// Resolves the module root the same way the shell tools did: the parent of
/// the `bin` directory that holds the wrapper and this binary.
pub fn module_dir() -> PathBuf {
    if let Some(value) = std::env::var_os("MMCTL_MODDIR") {
        if !value.is_empty() {
            return PathBuf::from(value);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent().and_then(Path::parent) {
            if root.join("module.prop").is_file() {
                return root.to_path_buf();
            }
        }
    }
    PathBuf::from("/data/adb/modules/modules_magisk")
}

pub fn module_version() -> String {
    let path = module_dir().join("module.prop");
    read_to_string(&path)
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("version=").map(str::to_string))
        })
        .unwrap_or_default()
}

pub fn find_binary(override_var: &str, name: &str, fallbacks: &[&str]) -> Option<String> {
    if let Some(value) = std::env::var_os(override_var) {
        if !value.is_empty() {
            let path = PathBuf::from(value);
            if path.is_file() {
                return Some(path.to_string_lossy().into_owned());
            }
            return None;
        }
    }
    if command_exists(name) {
        return Some(name.to_string());
    }
    fallbacks
        .iter()
        .find(|candidate| Path::new(candidate).is_file())
        .map(|candidate| (*candidate).to_string())
}

pub fn getprop(program: &str, key: &str) -> String {
    command_stdout(program, &[key]).unwrap_or_default()
}

/// Advisory whole-file lock backed by `flock(2)`.
pub struct FileLock {
    file: File,
}

impl FileLock {
    pub fn acquire(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        // SAFETY: the fd is owned by `file` for the whole call.
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { file })
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // SAFETY: the fd is still owned by `self.file`.
        let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// Splits a whitespace-separated list into owned strings.
pub fn words(value: &str) -> Vec<String> {
    value.split_whitespace().map(ToOwned::to_owned).collect()
}

/// Reads a file as a NUL-separated command line (used for `/proc/<pid>`).
pub fn read_cmdline(path: &Path) -> Option<Vec<String>> {
    let mut file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    Some(
        buf.split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .collect(),
    )
}

/// Converts a possibly quoted shell-ish argument list to `OsString`s.
pub fn to_os_args(args: &[String]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}
