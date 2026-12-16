//! Typed operation requests, outputs, errors and classification.
//!
//! One request enum is the seam the UI handlers and the future HTTPS API both
//! call. UI-only view state (tab focus, cursor/selection, dialogs, help) is
//! deliberately not an operation: it has no variant here and stays in handlers.

use thiserror::Error;

use crate::model::ids::PatternId;

use super::super::songs::SongRow;

/// Which side-effect family an operation belongs to. The classification drives
/// summaries (only document/file mutations summarise), undo/dirty handling and
/// the inventory in ticket 02. UI-only view state is not an operation class
/// here because no shared operation may perform it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationClass {
    /// Applies to the live song under the existing per-operation undo/dirty rules.
    DocumentMutation,
    /// Reads or writes files in the workspace; destructive calls need a confirm flag.
    FileOperation,
    /// Playback/settings style state: no undo snapshot, no dirty marking, no summary.
    AppState,
    /// Side-effect free; never recorded as a summary.
    Read,
}

/// Which confirmation a destructive or dirty-sensitive call requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmationKind {
    /// Opening/creating over a dirty song discards its unsaved edits.
    Discard,
    /// Saving as onto an existing file replaces it.
    Overwrite,
    /// Deleting (or otherwise replacing) something the user confirmed in a dialog.
    Confirm,
}

/// Explicit confirmations for destructive file operations and their document
/// analogues. The UI proves them through its dialogs; an API caller proves them
/// with the matching flag. Absence is a structured `confirmation_needed` error,
/// never a silent proceed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConfirmFlags {
    /// Permit discarding a dirty open song (open/new over it).
    pub discard: bool,
    /// Permit overwriting an existing target file (save-as).
    pub overwrite: bool,
    /// Permit a delete/replace the user has confirmed.
    pub confirm: bool,
}

impl ConfirmFlags {
    /// No confirmation supplied; the safe default for every caller.
    pub const fn none() -> Self {
        Self {
            discard: false,
            overwrite: false,
            confirm: false,
        }
    }

    /// The `confirm` flag supplied, as a confirmed dialog or API caller gives it.
    pub const fn confirmed() -> Self {
        Self {
            discard: false,
            overwrite: false,
            confirm: true,
        }
    }

    fn allows(self, kind: ConfirmationKind) -> bool {
        match kind {
            ConfirmationKind::Discard => self.discard,
            ConfirmationKind::Overwrite => self.overwrite,
            ConfirmationKind::Confirm => self.confirm,
        }
    }
}

/// Fail with `confirmation_needed` unless `flags` carries `kind`'s flag.
pub fn require_confirmation(
    kind: ConfirmationKind,
    flags: &ConfirmFlags,
    message: impl Into<String>,
) -> Result<(), OperationError> {
    if flags.allows(kind) {
        Ok(())
    } else {
        Err(OperationError::ConfirmationNeeded {
            message: message.into(),
        })
    }
}

/// A structured operation failure. `code` is the stable API-envelope vocabulary.
#[derive(Debug, Error)]
pub enum OperationError {
    /// A destructive/dirty-sensitive call lacked its confirm flag.
    #[error("confirmation needed: {message}")]
    ConfirmationNeeded { message: String },
    /// The named song or pattern does not exist.
    #[error("not found: {resource}")]
    NotFound { resource: String },
    /// An input (file name, pattern name, …) failed validation.
    #[error("validation failed: {message}")]
    ValidationFailed { message: String },
    /// The caller may not perform this operation (auth/guard failures land here).
    #[error("forbidden: {message}")]
    Forbidden { message: String },
    /// Reading or writing the workspace failed.
    #[error("io error: {message}")]
    Io { message: String },
}

impl OperationError {
    /// The bare human message, without the `code:` display prefix. UI
    /// handlers show this as the status line text, exactly as the storage
    /// errors read before the operation layer existed.
    pub fn message(&self) -> String {
        match self {
            Self::ConfirmationNeeded { message }
            | Self::ValidationFailed { message }
            | Self::Forbidden { message }
            | Self::Io { message } => message.clone(),
            Self::NotFound { resource } => format!("not found: {resource}"),
        }
    }

    /// The stable structured code for this failure.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ConfirmationNeeded { .. } => "confirmation_needed",
            Self::NotFound { .. } => "not_found",
            Self::ValidationFailed { .. } => "validation_failed",
            Self::Forbidden { .. } => "forbidden",
            Self::Io { .. } => "io_error",
        }
    }
}

/// The shared operation requests. Only families migrated onto the layer have
/// variants; unmigrated UI actions stay direct until their own slice.
#[derive(Debug, Clone, PartialEq)]
pub enum OperationRequest {
    /// List the songs in the workspace (read family).
    ListSongs,
    /// Rename one pool pattern (document-mutation family).
    RenamePattern { pattern_id: PatternId, name: String },
    /// Delete one pool pattern and its arrangement slots. Deleting a pattern
    /// still referenced by the arrangement requires `flags.confirm`.
    DeletePattern {
        pattern_id: PatternId,
        flags: ConfirmFlags,
    },
    /// Create a fresh untitled song, discarding a dirty open song only when
    /// `flags.discard` is set.
    NewSong { flags: ConfirmFlags },
    /// Open the song file `name`, discarding a dirty open song only when
    /// `flags.discard` is set.
    OpenSong { name: String, flags: ConfirmFlags },
    /// Save the open song to its bound filename. An untitled song has no
    /// binding to save to and fails validation; use `SaveSongAs`.
    SaveSong,
    /// Save the open song as `name`, replacing an existing other file only
    /// when `flags.overwrite` is set. Saving onto the bound name needs no
    /// flag.
    SaveSongAs { name: String, flags: ConfirmFlags },
    /// Rename the song file `name` to `new_name`, replacing an existing
    /// target only when `flags.overwrite` is set. Renaming the open song
    /// updates its saved-file binding; the document is untouched.
    RenameSong {
        name: String,
        new_name: String,
        flags: ConfirmFlags,
    },
    /// Delete the song file `name`. Always requires `flags.confirm`.
    /// Deleting the open song clears its binding and leaves the document
    /// open untitled and unsaved.
    DeleteSong { name: String, flags: ConfirmFlags },
}

impl OperationRequest {
    /// The side-effect family of this operation.
    pub fn classification(&self) -> OperationClass {
        match self {
            Self::ListSongs => OperationClass::Read,
            Self::RenamePattern { .. } | Self::DeletePattern { .. } => {
                OperationClass::DocumentMutation
            }
            Self::NewSong { .. }
            | Self::OpenSong { .. }
            | Self::SaveSong
            | Self::SaveSongAs { .. }
            | Self::RenameSong { .. }
            | Self::DeleteSong { .. } => OperationClass::FileOperation,
        }
    }

    /// The stable operation name used by the API surface.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ListSongs => "list_songs",
            Self::RenamePattern { .. } => "rename_pattern",
            Self::DeletePattern { .. } => "delete_pattern",
            Self::NewSong { .. } => "new_song",
            Self::OpenSong { .. } => "open_song",
            Self::SaveSong => "save_song",
            Self::SaveSongAs { .. } => "save_song_as",
            Self::RenameSong { .. } => "rename_song",
            Self::DeleteSong { .. } => "delete_song",
        }
    }
}

/// The typed result of one operation. Reads carry data; mutations carry the
/// facts a handler or summary needs, never UI-only state.
#[derive(Debug, Clone, PartialEq)]
pub enum OperationOutput {
    /// Every song file in the workspace, in table order.
    SongList(Vec<SongRow>),
    /// A pattern rename; `changed` is false for an unchanged-name no-op.
    PatternRenamed {
        pattern_id: PatternId,
        previous_name: String,
        name: String,
        changed: bool,
    },
    /// A pattern deletion and how many arrangement slots it removed.
    PatternDeleted {
        pattern_id: PatternId,
        name: String,
        removed_slots: usize,
    },
    /// A fresh untitled song replaced the open document; it has no binding.
    SongCreated,
    /// A song file became the open document under its bound name.
    SongOpened { name: String },
    /// The open song was saved to its bound name.
    SongSaved { name: String },
    /// The open song was saved under a new bound name.
    SongSavedAs {
        previous_name: Option<String>,
        name: String,
    },
    /// A song file was renamed; `was_open` says the open binding followed.
    /// `changed` is false for a same-name no-op.
    SongRenamed {
        previous_name: String,
        name: String,
        changed: bool,
        was_open: bool,
    },
    /// A song file was deleted; `was_open` says the open binding was
    /// cleared and the document left untitled.
    SongDeleted { name: String, was_open: bool },
}

impl OperationOutput {
    /// The concise history summary for a mutation, or `None` for reads and
    /// no-op mutations. Summaries are recorded only for API-originated
    /// mutations (ticket 10); this layer only produces the text.
    pub fn summary(&self) -> Option<String> {
        match self {
            Self::SongList(_) => None,
            Self::PatternRenamed { name, changed, .. } => {
                changed.then(|| format!("Renamed pattern \"{name}\""))
            }
            Self::PatternDeleted {
                name,
                removed_slots,
                ..
            } => Some(if *removed_slots > 0 {
                format!("Deleted pattern \"{name}\" ({removed_slots} arrangement slot(s))")
            } else {
                format!("Deleted pattern \"{name}\"")
            }),
            Self::SongCreated => Some("Created a new song".to_owned()),
            Self::SongOpened { name } => Some(format!("Opened song \"{name}\"")),
            Self::SongSaved { name } => Some(format!("Saved song \"{name}\"")),
            Self::SongSavedAs { name, .. } => Some(format!("Saved song as \"{name}\"")),
            Self::SongRenamed {
                previous_name,
                name,
                changed,
                ..
            } => changed.then(|| format!("Renamed song \"{previous_name}\" to \"{name}\"")),
            Self::SongDeleted { name, .. } => Some(format!("Deleted song \"{name}\"")),
        }
    }
}
