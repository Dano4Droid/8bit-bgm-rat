//! `.bgmrat-settings` persistence with a caller-supplied path.
//!
//! Every unreadable state degrades to [`Settings::default`]: a missing file, a read
//! error, malformed JSON, a wrong version or an out-of-range octave never surfaces an
//! error to the app. Tests inject a temp-directory path instead of changing directory.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::settings::Settings;

use super::atomic;
use super::errors::SaveError;

/// A settings file at a fixed, injectable path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    /// Point the store at `path`; the file itself may not exist yet.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The file this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load settings, degrading to the default on every failure class.
    pub fn load(&self) -> Settings {
        fs::read(&self.path)
            .ok()
            .and_then(|bytes| Settings::parse(&bytes).ok())
            .unwrap_or_default()
    }

    /// Validate and persist settings atomically.
    pub fn save(&self, settings: &Settings) -> Result<(), SaveError> {
        settings.validate().map_err(|source| SaveError::Settings {
            path: self.path.clone(),
            source,
        })?;
        atomic::write(&self.path, settings.to_json().as_bytes()).map_err(|source| SaveError::Io {
            path: self.path.clone(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{INPUT_OCTAVE_DEFAULT, INPUT_OCTAVE_MAX, SETTINGS_VERSION};
    use crate::storage::paths::SETTINGS_FILE_NAME;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let directory = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(directory.path().join(SETTINGS_FILE_NAME));
        (directory, store)
    }

    #[test]
    fn settings_round_trip_through_the_injected_path() {
        let (_directory, store) = store();
        assert_eq!(store.load(), Settings::default());

        let changed = Settings {
            version: SETTINGS_VERSION,
            input_octave: INPUT_OCTAVE_MAX,
        };
        store.save(&changed).unwrap();
        assert_eq!(store.load(), changed);
    }

    #[test]
    fn missing_file_yields_the_default() {
        let (_directory, store) = store();
        assert!(!store.path().exists());
        assert_eq!(store.load(), Settings::default());
    }

    #[test]
    fn unreadable_path_yields_the_default() {
        let directory = tempfile::tempdir().unwrap();
        // A directory at the file path makes the read fail with a non-NotFound error.
        let path = directory.path().join("occupied");
        fs::create_dir(&path).unwrap();
        let store = SettingsStore::new(path);
        assert_eq!(store.load(), Settings::default());
    }

    #[test]
    fn corrupt_file_yields_the_default() {
        let (_directory, store) = store();
        fs::write(store.path(), b"not json").unwrap();
        assert_eq!(store.load(), Settings::default());
    }

    #[test]
    fn wrong_version_yields_the_default() {
        let (_directory, store) = store();
        fs::write(store.path(), br#"{"version":2,"piano_octave":4}"#).unwrap();
        assert_eq!(store.load(), Settings::default());
    }

    #[test]
    fn out_of_range_octave_yields_the_default() {
        let (_directory, store) = store();
        fs::write(store.path(), br#"{"version":1,"piano_octave":9}"#).unwrap();
        assert_eq!(store.load(), Settings::default());
        assert_eq!(store.load().input_octave, INPUT_OCTAVE_DEFAULT);
    }

    #[test]
    fn save_refuses_an_invalid_octave_and_writes_nothing() {
        let (_directory, store) = store();
        let invalid = Settings {
            version: SETTINGS_VERSION,
            input_octave: INPUT_OCTAVE_MAX + 1,
        };
        assert!(matches!(
            store.save(&invalid),
            Err(SaveError::Settings { .. })
        ));
        assert!(!store.path().exists());
    }

    #[test]
    fn failed_atomic_save_keeps_the_previous_settings() {
        let (_directory, store) = store();
        store.save(&Settings::default()).unwrap();
        let previous = fs::read(store.path()).unwrap();

        let mut temporary = store.path().as_os_str().to_owned();
        temporary.push(".tmp");
        fs::create_dir(&temporary).unwrap();

        let changed = Settings {
            version: SETTINGS_VERSION,
            input_octave: INPUT_OCTAVE_MAX,
        };
        assert!(store.save(&changed).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), previous);
        assert_eq!(store.load(), Settings::default());
    }
}
