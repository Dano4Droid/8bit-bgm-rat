//! SFX workspace storage entry points.
//!
//! One plain UTF-8 JSON file per SFX in `<workspace>/sfx/<name>.bgmrat-sfx`
//! with `format` = `8bit-bgm-rat-sfx`, `version` = `1` and `voices` (1–4
//! Pyxel MML strings). Unknown extra top-level fields are ignored; writes
//! validate every voice first and replace the target atomically.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::storage::{FileEntry, FileNameError, atomic, validate_file_name};

use super::document::SfxDocument;
use super::error::SfxError;

/// The marker stored in every saved SFX document.
pub const SFX_FORMAT: &str = "8bit-bgm-rat-sfx";
/// The saved SFX document version.
pub const SFX_VERSION: u32 = 1;
/// Extension of a saved SFX document.
pub const SFX_EXTENSION: &str = "bgmrat-sfx";
/// Workspace folder holding saved SFX documents.
pub const SFX_DIR: &str = "sfx";

/// Validate an SFX document name with SFX-specific wording.
pub fn validate_name(name: &str) -> Result<(), FileNameError> {
    validate_file_name(name, "sfx")
}

/// The path an SFX named `name` saves to in `directory`.
pub fn sfx_path(directory: &Path, name: &str) -> PathBuf {
    directory
        .join(SFX_DIR)
        .join(format!("{name}.{SFX_EXTENSION}"))
}

/// Every saved SFX in `<directory>/sfx/`, sorted case-insensitively; a missing
/// `sfx/` folder is an empty list rather than an error.
pub fn list_sfx(directory: &Path) -> io::Result<Vec<FileEntry>> {
    let folder = directory.join(SFX_DIR);
    let read_dir = match fs::read_dir(&folder) {
        Ok(read_dir) => read_dir,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut entries = Vec::new();
    for entry in read_dir {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension() != Some(OsStr::new(SFX_EXTENSION)) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        entries.push(FileEntry {
            name: name.to_owned(),
            modified: entry
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok()),
        });
    }
    entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));
    Ok(entries)
}

/// Read, parse and validate one saved SFX file. Nothing is mutated on failure.
pub fn load_sfx(path: &Path) -> Result<SfxDocument, SfxError> {
    let bytes = fs::read(path).map_err(|error| SfxError::Load {
        message: format!("cannot read {}: {error}", path.display()),
    })?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| SfxError::Load {
        message: format!("cannot parse {}: {error}", path.display()),
    })?;
    let object = value.as_object().ok_or_else(|| SfxError::Load {
        message: format!(
            "{} is not a {SFX_FORMAT} document (expected a JSON object)",
            path.display()
        ),
    })?;
    let format = object.get("format").and_then(Value::as_str);
    if format != Some(SFX_FORMAT) {
        let found = format.map_or_else(|| "missing".to_owned(), |s| format!("{s:?}"));
        return Err(SfxError::Load {
            message: format!(
                "{} is not a {SFX_FORMAT} document (found {found})",
                path.display()
            ),
        });
    }
    let version = object.get("version").and_then(Value::as_u64);
    if version != Some(u64::from(SFX_VERSION)) {
        let found = match version {
            Some(version) => version.to_string(),
            None => "missing or not a number".to_owned(),
        };
        return Err(SfxError::Load {
            message: format!(
                "{} has unsupported SFX document version {found}",
                path.display()
            ),
        });
    }
    let raw_voices = object
        .get("voices")
        .and_then(Value::as_array)
        .ok_or_else(|| SfxError::Load {
            message: format!("{} is missing a valid \"voices\" array", path.display()),
        })?;
    let mut voices = Vec::with_capacity(raw_voices.len());
    for (index, voice) in raw_voices.iter().enumerate() {
        let Some(text) = voice.as_str() else {
            return Err(SfxError::Load {
                message: format!("{} voice {} is not a string", path.display(), index + 1),
            });
        };
        voices.push(text.to_owned());
    }
    let document = SfxDocument::from_voices(voices).map_err(|error| SfxError::Load {
        message: format!("{}: {}", path.display(), error.message()),
    })?;
    document.validate().map_err(|error| SfxError::Load {
        message: match error {
            SfxError::Validation { voice, message } => {
                format!("{}: voice {voice}: {message}", path.display())
            }
            other => format!("{}: {other}", path.display()),
        },
    })?;
    Ok(document)
}

/// Move one saved SFX file to `new_name`. A same-name rename is a no-op; a
/// case-only rename moves the file without removing it first. An existing
/// other target needs `overwrite` and is replaced only after validation.
pub fn rename_sfx(
    directory: &Path,
    name: &str,
    new_name: &str,
    overwrite: bool,
) -> Result<bool, SfxError> {
    validate_sfx_name(name)?;
    validate_sfx_name(new_name)?;
    if name == new_name {
        return Ok(false);
    }
    let source = sfx_path(directory, name);
    let target = sfx_path(directory, new_name);
    if !source.is_file() {
        return Err(SfxError::Io {
            message: format!("SFX \"{name}\" not found"),
        });
    }
    if same_file(&source, &target) {
        fs::rename(&source, &target).map_err(|error| rename_error(name, error))?;
        return Ok(true);
    }
    if target.exists() {
        if !overwrite {
            return Err(SfxError::ConfirmationNeeded {
                message: format!("an SFX named {new_name} already exists"),
            });
        }
        fs::remove_file(&target).map_err(|error| rename_error(name, error))?;
    }
    fs::rename(&source, &target).map_err(|error| rename_error(name, error))?;
    Ok(true)
}

/// Remove one saved SFX file. Missing files fail with a user-visible error.
pub fn delete_sfx(directory: &Path, name: &str) -> Result<(), SfxError> {
    validate_sfx_name(name)?;
    let path = sfx_path(directory, name);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(SfxError::Io {
            message: format!("SFX \"{name}\" not found"),
        }),
        Err(error) => Err(SfxError::Io {
            message: format!("cannot delete SFX {name}: {error}"),
        }),
    }
}

fn validate_sfx_name(name: &str) -> Result<(), SfxError> {
    validate_name(name).map_err(|error| SfxError::InvalidName {
        message: error.message().to_owned(),
    })
}

fn rename_error(name: &str, error: io::Error) -> SfxError {
    SfxError::Io {
        message: format!("cannot rename SFX {name}: {error}"),
    }
}

fn same_file(left: &Path, right: &Path) -> bool {
    left.canonicalize()
        .ok()
        .zip(right.canonicalize().ok())
        .is_some_and(|(left, right)| left == right)
}

/// Validate every voice, then atomically write `path` as plain JSON.
pub fn save_sfx(path: &Path, document: &SfxDocument) -> Result<(), SfxError> {
    document.validate()?;
    #[derive(Serialize)]
    struct SavedSfx<'a> {
        format: &'static str,
        version: u32,
        voices: &'a [String],
    }
    let saved = SavedSfx {
        format: SFX_FORMAT,
        version: SFX_VERSION,
        voices: document.voices(),
    };
    let mut bytes = serde_json::to_vec_pretty(&saved).map_err(|error| SfxError::Io {
        message: format!("cannot serialize {}: {error}", path.display()),
    })?;
    bytes.push(b'\n');
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| SfxError::Io {
            message: format!("cannot create {}: {error}", parent.display()),
        })?;
    }
    atomic::write(path, &bytes).map_err(|error| SfxError::Io {
        message: format!("writing {}: {error}", path.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfx_names_use_sfx_wording_for_every_rule() {
        let long = "a".repeat(249);
        let cases = [
            ("", "sfx name must not be empty"),
            ("   ", "sfx name must not be empty"),
            (
                " leading",
                "sfx name must not have leading or trailing whitespace",
            ),
            (
                "trailing ",
                "sfx name must not have leading or trailing whitespace",
            ),
            ("..", "sfx name must not be a traversal component"),
            (".", "sfx name must not be a traversal component"),
            ("a/b", "sfx name must not contain path separators"),
            (r"a\b", "sfx name must not contain path separators"),
            ("trailingdot.", "sfx name must not end with a dot"),
            (long.as_str(), "sfx name exceeds 248 characters"),
            (
                "bad:name",
                "sfx name contains characters that are invalid in a file name",
            ),
            (
                "bad*name",
                "sfx name contains characters that are invalid in a file name",
            ),
            (
                "tab\tname",
                "sfx name contains characters that are invalid in a file name",
            ),
            ("CON", "sfx name \"CON\" is a reserved device name"),
            ("con.txt", "sfx name \"con.txt\" is a reserved device name"),
        ];
        for (name, message) in cases {
            let error = validate_name(name).expect_err("must reject");
            assert_eq!(error.message(), message, "{name:?}");
        }
    }

    #[test]
    fn safe_sfx_names_pass() {
        for valid in ["sting", "my.sfx", "café", "Sound (1)", "a..b", "a"] {
            assert!(validate_name(valid).is_ok(), "{valid:?} must pass");
        }
    }
}
