//! Shared filesystem, process and Android helpers.
//!
//! Every helper is best-effort: callers decide whether a failure is fatal.
//! Nothing here panics or unwraps.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Root for all module state, shared with the shell backend.
pub const DATA_ROOT: &str = "/data/adb/modules_magisk";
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

/// Rewrites an existing file without replacing its inode.
///
/// The systemless hosts bind-mount follows the inode, so rename/unlink would
/// hide the update until reboot. Writing before `set_len` also avoids the
/// window where a truncated hosts file briefly lets blocked names resolve.
pub fn write_in_place(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.write_all(data)?;
    file.set_len(data.len() as u64)?;
    file.flush()?;
    file.sync_all()
}

/// Writes a sysfs/procfs or otherwise non-atomic file.
pub fn write_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, data)
}

/// Writes a regular file through a temporary file and an atomic rename.
/// The existing mode is preserved when the target already exists.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tmp".to_string());
    let tmp = parent.join(format!(".{name}.tmp.{}", std::process::id()));
    let mode = fs::metadata(path)
        .ok()
        .map(|meta| meta.permissions().mode() & 0o777);
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(data)?;
        file.flush()?;
        file.sync_all()?;
    }
    if let Some(mode) = mode {
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(mode));
    }
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    // Persist the directory entry; a lost rename after power loss would bring
    // back the previous file.
    if let Ok(dir) = fs::File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(())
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

/// Kernel boot id. It changes on every reboot, which lets lock holders from a
/// previous boot be detected even when their pid has been reused.
/// `MM_BOOT_ID_FILE` overrides the path for tests.
pub fn boot_id() -> String {
    let path = env_path("MM_BOOT_ID_FILE", "/proc/sys/kernel/random/boot_id");
    read_trim(&path).unwrap_or_default()
}

/// Runs a program with a deadline. On timeout the child is killed and `None`
/// is returned, so a stuck `dumpsys`/`settings` cannot hold a lock forever.
pub fn command_timeout(program: &str, args: &[&str], timeout: Duration) -> Option<Output> {
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: setpgid in pre_exec is async-signal-safe. The process group
    // lets a timeout kill any children that inherited the pipes.
    unsafe {
        command.pre_exec(|| {
            let _ = libc::setpgid(0, 0);
            Ok(())
        });
    }
    let mut child = command.spawn().ok()?;
    let pgid = child.id() as i32;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (out_tx, out_rx) = std::sync::mpsc::channel();
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    let out_reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut stream) = stdout {
            let _ = stream.read_to_end(&mut data);
        }
        let _ = out_tx.send(data);
    });
    let err_reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut stream) = stderr {
            let _ = stream.read_to_end(&mut data);
        }
        let _ = err_tx.send(data);
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    // SAFETY: killpg targets only the process group we created.
                    unsafe {
                        libc::killpg(pgid, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                // SAFETY: killpg targets only the process group we created.
                unsafe {
                    libc::killpg(pgid, libc::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    // The child may have daemonized a grandchild that still holds the pipes;
    // wait a little, then kill the process group so the readers can finish.
    let stdout = read_with_grace(&out_rx, pgid);
    let stderr = read_with_grace(&err_rx, pgid);
    let out_ok = out_reader.join().is_ok();
    let err_ok = err_reader.join().is_ok();
    if !out_ok || !err_ok {
        return None;
    }
    status.map(|status| Output {
        status,
        stdout,
        stderr,
    })
}

fn read_with_grace(rx: &std::sync::mpsc::Receiver<Vec<u8>>, pgid: i32) -> Vec<u8> {
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(data) => data,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            // SAFETY: killpg targets only the process group we created.
            unsafe {
                libc::killpg(pgid, libc::SIGKILL);
            }
            rx.recv().unwrap_or_default()
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Vec::new(),
    }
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

/// Advisory whole-file lock backed by `flock(2)`.
pub struct FileLock {
    file: File,
}

impl FileLock {
    /// Tries `LOCK_EX|LOCK_NB` up to `tries` times, sleeping 200 ms between
    /// attempts. Returns `WouldBlock` when the lock stays busy.
    pub fn acquire(path: &Path, tries: u32) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let attempts = tries.max(1);
        let mut attempt = 0;
        loop {
            // SAFETY: the fd is owned by `file` for the whole call.
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if rc == 0 {
                return Ok(Self { file });
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::WouldBlock || attempt + 1 >= attempts {
                return Err(error);
            }
            attempt += 1;
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // SAFETY: the fd is still owned by `self.file`.
        let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_timeout_returns_when_grandchild_holds_the_pipe() {
        let started = Instant::now();
        let output = command_timeout("sh", &["-c", "sleep 5 & echo hi"], Duration::from_secs(10));
        assert!(output.is_some());
        if let Some(output) = output {
            assert!(String::from_utf8_lossy(&output.stdout).contains("hi"));
        }
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
