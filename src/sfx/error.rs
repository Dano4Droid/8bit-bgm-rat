//! Typed SFX domain/storage failures.
//!
//! Every failure carries one user-facing message; validation failures keep
//! Pyxel's exact `MML:<pos>: <message>` text so the UI and API never invent a
//! second MML dialect.

use thiserror::Error;

/// Why an SFX document, name or operation was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SfxError {
    /// The document would leave the 1..=4 voice bounds.
    #[error("{message}")]
    VoiceCount { message: String },
    /// The name failed the shared workspace file-name validator.
    #[error("{message}")]
    InvalidName { message: String },
    /// One voice failed Pyxel's MML parser; `voice` is 1-based and `message`
    /// is Pyxel's exact error.
    #[error("voice {voice}: {message}")]
    Validation { voice: usize, message: String },
    /// An existing target needs an explicit overwrite confirmation.
    #[error("{message}")]
    ConfirmationNeeded { message: String },
    /// A saved file failed structural or MML validation.
    #[error("{message}")]
    Load { message: String },
    /// An undo/redo request has no snapshot to restore.
    #[error("{message}")]
    History { message: String },
    /// The operation would collide with the active document's binding.
    #[error("{message}")]
    Conflict { message: String },
    /// Reading, writing or serializing the workspace failed.
    #[error("{message}")]
    Io { message: String },
}

impl SfxError {
    /// The bare user-facing message, without a class prefix.
    pub fn message(&self) -> String {
        self.to_string()
    }
}
