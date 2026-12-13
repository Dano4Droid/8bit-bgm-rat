//! File naming and directory scanning for the four on-disk kinds.
//!
//! Names are stored without their extension, so a table entry maps back to its file
//! with [`song_path`] or [`template_path`].

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Extension of a self-contained song file.
pub const SONG_EXTENSION: &str = "bgmrat";
/// Extension of a standalone library template.
pub const TEMPLATE_EXTENSION: &str = "bgmrat-config";
/// File name of the app-level settings file.
pub const SETTINGS_FILE_NAME: &str = ".bgmrat-settings";

/// One row of the Songs or Configs table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// File stem, without the extension.
    pub name: String,
    /// Last modification time, `None` when the platform or filesystem lacks one.
    pub modified: Option<SystemTime>,
}

/// The path a song named `name` saves to in `directory`.
pub fn song_path(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{name}.{SONG_EXTENSION}"))
}

/// The path a template named `name` saves to in `directory`.
pub fn template_path(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{name}.{TEMPLATE_EXTENSION}"))
}

/// Every song file in `directory`, sorted case-insensitively by name.
pub fn list_songs(directory: &Path) -> io::Result<Vec<FileEntry>> {
    list_by_extension(directory, SONG_EXTENSION)
}

/// Every template file in `directory`, sorted case-insensitively by name.
pub fn list_templates(directory: &Path) -> io::Result<Vec<FileEntry>> {
    list_by_extension(directory, TEMPLATE_EXTENSION)
}

fn list_by_extension(directory: &Path, extension: &str) -> io::Result<Vec<FileEntry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension() != Some(OsStr::new(extension)) {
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
    entries.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(directory: &Path, name: &str) {
        fs::write(directory.join(name), b"{}").unwrap();
    }

    #[test]
    fn listing_selects_the_extension_skips_directories_and_sorts() {
        let directory = tempfile::tempdir().unwrap();
        write(directory.path(), "Beta.bgmrat");
        write(directory.path(), "alpha.bgmrat");
        write(directory.path(), "template.bgmrat-config");
        write(directory.path(), "notes.txt");
        fs::create_dir(directory.path().join("folder.bgmrat")).unwrap();

        let songs = list_songs(directory.path()).unwrap();
        let names: Vec<&str> = songs.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Beta"]);
        assert!(songs.iter().all(|entry| entry.modified.is_some()));
    }

    #[test]
    fn templates_are_listed_without_the_two_part_extension() {
        let directory = tempfile::tempdir().unwrap();
        write(directory.path(), "one.bgmrat-config");
        write(directory.path(), "two.bgmrat");

        let templates = list_templates(directory.path()).unwrap();
        let names: Vec<&str> = templates.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["one"]);
    }

    #[test]
    fn missing_directory_is_an_io_error_not_a_panic() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("gone");
        assert!(list_songs(&missing).is_err());
    }

    #[test]
    fn entries_map_back_to_their_file_names() {
        let directory = Path::new("/songs");
        assert_eq!(
            song_path(directory, "Demo"),
            PathBuf::from("/songs/Demo.bgmrat")
        );
        assert_eq!(
            template_path(directory, "Kit"),
            PathBuf::from("/songs/Kit.bgmrat-config")
        );
    }
}
