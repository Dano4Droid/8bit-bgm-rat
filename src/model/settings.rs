//! The `.bgmrat-settings` model: app-level preferences, persisted octave only.
//!
//! Parsing and validation are pure functions over the file bytes; the storage layer
//! owns the path and the silent fallback. The file holds `version` and the input octave
//! the spec calls `piano_octave`; the Rust field is named for what it means.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Document version accepted by this build.
pub const SETTINGS_VERSION: u32 = 1;
/// Lowest input octave.
pub const INPUT_OCTAVE_MIN: u8 = 0;
/// Highest input octave.
pub const INPUT_OCTAVE_MAX: u8 = 4;
/// Octave a fresh profile starts on.
pub const INPUT_OCTAVE_DEFAULT: u8 = 2;

/// App-level preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub version: u32,
    #[serde(rename = "piano_octave")]
    pub input_octave: u8,
}

/// Why settings bytes are unusable. The storage layer maps every variant to the default.
#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("settings JSON is malformed: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("unsupported settings version {0}")]
    Version(u32),
    #[error("input octave {0} is outside {INPUT_OCTAVE_MIN}..={INPUT_OCTAVE_MAX}")]
    InputOctave(u8),
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            input_octave: INPUT_OCTAVE_DEFAULT,
        }
    }
}

impl Settings {
    /// Validate the version and the octave range.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.version != SETTINGS_VERSION {
            return Err(SettingsError::Version(self.version));
        }
        if !(INPUT_OCTAVE_MIN..=INPUT_OCTAVE_MAX).contains(&self.input_octave) {
            return Err(SettingsError::InputOctave(self.input_octave));
        }
        Ok(())
    }

    /// Parse bytes and validate them; never touches the filesystem.
    pub fn parse(bytes: &[u8]) -> Result<Self, SettingsError> {
        let settings: Self = serde_json::from_slice(bytes)?;
        settings.validate()?;
        Ok(settings)
    }

    /// Serialize in canonical form; never touches the filesystem.
    pub fn to_json(self) -> String {
        serde_json::to_string(&self).expect("settings fields always serialize")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_version_one_and_octave_two() {
        let settings = Settings::default();
        assert!(settings.validate().is_ok());
        assert_eq!(settings.to_json(), "{\"version\":1,\"piano_octave\":2}");
    }

    #[test]
    fn parse_accepts_a_valid_file() {
        let parsed = Settings::parse(br#"{"version":1,"piano_octave":4}"#).unwrap();
        assert_eq!(parsed.input_octave, 4);
    }

    #[test]
    fn wrong_version_is_rejected() {
        let error = Settings::parse(br#"{"version":2,"piano_octave":2}"#).unwrap_err();
        assert!(matches!(error, SettingsError::Version(2)));
    }

    #[test]
    fn out_of_range_octave_is_rejected() {
        let error = Settings::parse(br#"{"version":1,"piano_octave":5}"#).unwrap_err();
        assert!(matches!(error, SettingsError::InputOctave(5)));
    }

    #[test]
    fn malformed_and_incomplete_files_are_rejected() {
        assert!(matches!(
            Settings::parse(b"not json").unwrap_err(),
            SettingsError::Malformed(_)
        ));
        assert!(matches!(
            Settings::parse(br#"{"version":1}"#).unwrap_err(),
            SettingsError::Malformed(_)
        ));
    }
}
