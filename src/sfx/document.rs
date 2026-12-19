//! The SFX document model: one to four Pyxel MML voice strings.
//!
//! Text is authoritative and stored exactly as entered; validation always
//! runs through Pyxel's public `Sound::set_mml` parser so error positions and
//! messages match Pyxel itself.

use std::sync::PoisonError;

use pyxel::Sound;

use super::error::SfxError;

/// The minimum number of voices an SFX document holds.
pub const MIN_VOICES: usize = 1;
/// The maximum number of voices an SFX document holds (Pyxel's four channels).
pub const MAX_VOICES: usize = 4;

/// Validate one Pyxel MML voice string with Pyxel's own parser.
pub fn validate_voice(code: &str) -> Result<(), String> {
    let sound = Sound::new();
    sound
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set_mml(code)
}

/// An SFX document: one to four canonical Pyxel MML voice strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxDocument {
    voices: Vec<String>,
}

impl Default for SfxDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl SfxDocument {
    /// A new document: one empty voice.
    pub fn new() -> Self {
        Self {
            voices: vec![String::new()],
        }
    }

    /// Build a document from existing voice strings, enforcing the count.
    pub fn from_voices(voices: Vec<String>) -> Result<Self, SfxError> {
        let count = voices.len();
        if !(MIN_VOICES..=MAX_VOICES).contains(&count) {
            return Err(SfxError::VoiceCount {
                message: format!(
                    "SFX document must contain {MIN_VOICES} to {MAX_VOICES} voices (found {count})"
                ),
            });
        }
        Ok(Self { voices })
    }

    /// Every voice string in order.
    pub fn voices(&self) -> &[String] {
        &self.voices
    }

    /// One voice string by index.
    pub fn voice(&self, index: usize) -> Option<&str> {
        self.voices.get(index).map(String::as_str)
    }

    /// Replace one voice string; empty when the index or text did not change.
    pub fn set_voice(&mut self, index: usize, text: String) -> bool {
        let Some(slot) = self.voices.get_mut(index) else {
            return false;
        };
        if *slot == text {
            return false;
        }
        *slot = text;
        true
    }

    /// Append an empty voice; returns its index.
    pub fn add_voice(&mut self) -> Result<usize, SfxError> {
        if self.voices.len() >= MAX_VOICES {
            return Err(SfxError::VoiceCount {
                message: format!("SFX supports at most {MAX_VOICES} voices"),
            });
        }
        self.voices.push(String::new());
        Ok(self.voices.len() - 1)
    }

    /// Remove one voice when more than one remains; returns its old index.
    pub fn remove_voice(&mut self, index: usize) -> Result<usize, SfxError> {
        if self.voices.len() <= MIN_VOICES {
            return Err(SfxError::VoiceCount {
                message: format!("SFX must keep at least {MIN_VOICES} voice"),
            });
        }
        if index >= self.voices.len() {
            return Err(SfxError::VoiceCount {
                message: format!("no SFX voice at index {index}"),
            });
        }
        self.voices.remove(index);
        Ok(index)
    }

    /// Validate every voice with Pyxel, reporting the first failure.
    pub fn validate(&self) -> Result<(), SfxError> {
        for (index, text) in self.voices.iter().enumerate() {
            if let Err(message) = validate_voice(text) {
                return Err(SfxError::Validation {
                    voice: index + 1,
                    message,
                });
            }
        }
        Ok(())
    }
}
