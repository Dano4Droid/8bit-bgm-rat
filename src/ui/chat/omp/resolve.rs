//! Omp binary resolution and the `--version` probe: env override ->
//! `%LOCALAPPDATA%\omp\omp.exe` -> spawnable PATH `omp.exe`, with
//! `.cmd`/`.bat` shims rejected, plus version parsing against the
//! 19.4.1 supported floor. Pure seams take their environment inputs
//! as parameters so tests need no process-env mutation.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Environment variable overriding the omp binary path.
pub(super) const ENV_OMP_BIN: &str = "BGMRAT_OMP_BIN";
/// Oldest omp version the chat tab treats as supported.
pub(super) const MINIMUM_VERSION: (u32, u32, u32) = (19, 4, 1);
/// How long the `--version` probe may run before the child is killed.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Windows `CREATE_NO_WINDOW`: spawn hidden, with no console flash.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Resolve the omp executable: forced path (tests), then
/// `BGMRAT_OMP_BIN`, then `%LOCALAPPDATA%\omp\omp.exe`, then the first
/// spawnable `omp.exe` on PATH. Shim (`.cmd`/`.bat`) candidates are
/// rejected with an error naming `BGMRAT_OMP_BIN`.
pub(super) fn resolve_omp_binary(
    forced: Option<&Path>,
    env_override: Option<&OsString>,
    local_appdata: Option<&Path>,
    path_var: Option<&OsString>,
) -> Result<PathBuf, String> {
    if let Some(path) = forced {
        if is_shim(path) {
            return Err(shim_message(path));
        }
        return Ok(path.to_path_buf());
    }
    if let Some(raw) = env_override
        && !raw.is_empty()
    {
        let path = PathBuf::from(raw);
        if is_shim(&path) {
            return Err(shim_message(&path));
        }
        return Ok(path);
    }
    if let Some(base) = local_appdata {
        let candidate = base.join("omp").join("omp.exe");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let mut shim_found: Option<PathBuf> = None;
    if let Some(path_var) = path_var {
        for dir in std::env::split_paths(path_var) {
            let exe = dir.join("omp.exe");
            if exe.is_file() {
                return Ok(exe);
            }
            if shim_found.is_none() {
                for extension in ["cmd", "bat"] {
                    let shim = dir.join(format!("omp.{extension}"));
                    if shim.is_file() {
                        shim_found = Some(shim);
                        break;
                    }
                }
            }
        }
    }
    if let Some(shim) = shim_found {
        return Err(shim_message(&shim));
    }
    Err("omp not found: install omp, or set BGMRAT_OMP_BIN to the omp.exe path".to_owned())
}

fn is_shim(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
        .unwrap_or(false)
}

fn shim_message(path: &Path) -> String {
    format!(
        "{} is a .cmd/.bat shim, which cannot be spawned headless here; \
         set BGMRAT_OMP_BIN to the real omp.exe",
        path.display()
    )
}

/// Parse a version triple out of `--version` output (`omp/19.7.0`);
/// a two-part version counts its patch as zero.
pub(super) fn parse_omp_version(text: &str) -> Option<(u32, u32, u32)> {
    let bytes = text.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        if bytes[start].is_ascii_digit()
            && let Some(version) = parse_version_at(&text[start..])
        {
            return Some(version);
        }
        start += 1;
    }
    None
}

fn parse_version_at(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts: Vec<u32> = Vec::new();
    let mut rest = text;
    loop {
        let digits: usize = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || parts.len() == 3 {
            break;
        }
        parts.push(rest[..digits].parse().ok()?);
        rest = &rest[digits..];
        if rest.starts_with('.') && rest[1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            rest = &rest[1..];
        } else {
            break;
        }
    }
    if parts.len() >= 2 {
        Some((parts[0], parts[1], parts.get(2).copied().unwrap_or(0)))
    } else {
        None
    }
}

/// Whether `version` predates the supported minimum.
pub(super) fn version_is_outdated(version: (u32, u32, u32)) -> bool {
    version < MINIMUM_VERSION
}

pub(super) fn format_version(version: (u32, u32, u32)) -> String {
    format!("{}.{}.{}", version.0, version.1, version.2)
}

/// A command with stdin available for the caller to configure and the
/// hidden/no-console Windows behaviour every omp spawn needs.
pub(super) fn hidden_command(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Run `<exe> --version` to completion within [`PROBE_TIMEOUT`],
/// killing the child past the deadline; returns its first output line.
pub(super) fn probe_binary(exe: &Path) -> Result<String, String> {
    let mut child = hidden_command(exe)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("could not run omp at {}: {error}", exe.display()))?;
    let deadline = Instant::now() + PROBE_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "omp --version timed out at {}; set BGMRAT_OMP_BIN to a working omp.exe",
                    exe.display()
                ));
            }
            Err(error) => {
                return Err(format!("could not run omp at {}: {error}", exe.display()));
            }
        }
    };
    let mut output = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut output);
    }
    if !status.success() {
        return Err(format!(
            "omp --version failed (exit {}) at {}",
            status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "?".into()),
            exe.display()
        ));
    }
    output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("omp --version produced no output at {}", exe.display()))
}
