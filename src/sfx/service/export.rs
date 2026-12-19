//! SFX MML asset export: validate every voice, refuse silent documents,
//! require a bound name, write per-voice files atomically under
//! `export/sfx/<name>/`, and remove stale voice files after success.

use std::fs;
use std::path::Path;

use crate::storage::atomic;

use super::super::error::SfxError;
use super::SfxService;
use super::validate_sfx_name;

/// A successful export: workspace-relative written paths in voice order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxExport {
    pub paths: Vec<String>,
}

impl SfxService {
    /// Validate all voices with Pyxel, refuse documents with no Note command
    /// (`nothing to export`), require a saved name, then atomically write each
    /// non-empty voice to `export/sfx/<name>/voice-<index>.mml`. After all
    /// writes succeed, stale `voice-<n>.mml` files in that folder are removed;
    /// unrelated files are left untouched.
    pub fn export(&self) -> Result<SfxExport, SfxError> {
        self.document.validate()?;
        if !self.has_note() {
            return Err(SfxError::Export {
                message: "nothing to export".to_owned(),
            });
        }
        let Some(name) = self.filename.clone() else {
            return Err(SfxError::InvalidName {
                message: "untitled SFX has no filename; use Save As".to_owned(),
            });
        };
        validate_sfx_name(&name)?;
        let folder = self.workspace.join("export").join("sfx").join(&name);
        fs::create_dir_all(&folder).map_err(|error| SfxError::Io {
            message: format!("cannot create {}: {error}", folder.display()),
        })?;

        let relative_folder = format!("export/sfx/{name}");
        let mut paths = Vec::new();
        let mut written = Vec::new();
        for (index, text) in self.document.voices().iter().enumerate() {
            if text.trim().is_empty() {
                continue;
            }
            let file_name = format!("voice-{index}.mml");
            let path = folder.join(&file_name);
            atomic::write(&path, text.as_bytes()).map_err(|error| SfxError::Io {
                message: format!("exporting {}: {error}", path.display()),
            })?;
            paths.push(format!("{relative_folder}/{file_name}"));
            written.push(file_name);
        }
        remove_stale_voice_files(&folder, &written)?;
        Ok(SfxExport { paths })
    }
}

fn remove_stale_voice_files(folder: &Path, keep: &[String]) -> Result<(), SfxError> {
    let entries = fs::read_dir(folder).map_err(|error| SfxError::Io {
        message: format!("cannot list {}: {error}", folder.display()),
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| SfxError::Io {
            message: format!("cannot list {}: {error}", folder.display()),
        })?;
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            continue;
        };
        if !is_voice_asset_name(file_name) || keep.iter().any(|kept| kept == file_name) {
            continue;
        }
        let path = entry.path();
        fs::remove_file(&path).map_err(|error| SfxError::Io {
            message: format!("removing stale {}: {error}", path.display()),
        })?;
    }
    Ok(())
}

fn is_voice_asset_name(name: &str) -> bool {
    let Some(stem) = name
        .strip_prefix("voice-")
        .and_then(|rest| rest.strip_suffix(".mml"))
    else {
        return false;
    };
    !stem.is_empty() && stem.bytes().all(|byte| byte.is_ascii_digit())
}
