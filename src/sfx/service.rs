//! UI-independent SFX document service.
//!
//! Owns the working document, its saved-file binding, dirty flag, snapshot
//! history and the workspace storage operations (list, open, save, save-as,
//! rename, delete, close). The later AI API wraps this same seam; nothing here
//! knows about music models, the tracker, the generator or the UI.

use std::path::PathBuf;

use crate::storage::FileEntry;

use super::document::{MAX_VOICES, MIN_VOICES, SfxDocument, validate_voice};
use super::error::SfxError;
use super::history::SfxHistory;
use super::storage::{self, validate_name};

mod files;

/// The active SFX document and its workspace binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxService {
    workspace: PathBuf,
    document: SfxDocument,
    filename: Option<String>,
    dirty: bool,
    /// Content recorded at the last successful save of the bound file; kept
    /// separate from history so undo/redo can tell when the saved state is
    /// restored again.
    saved: Option<SfxDocument>,
    history: SfxHistory,
}

impl SfxService {
    /// A new untitled, clean SFX with one empty voice.
    pub fn new(workspace: impl Into<PathBuf>) -> Self {
        Self {
            workspace: workspace.into(),
            document: SfxDocument::new(),
            filename: None,
            dirty: false,
            saved: None,
            history: SfxHistory::default(),
        }
    }

    /// Every voice string in order.
    pub fn voices(&self) -> &[String] {
        self.document.voices()
    }

    /// One voice string by index.
    pub fn voice(&self, index: usize) -> Option<&str> {
        self.document.voice(index)
    }

    /// Number of voices (1..=4).
    pub fn voice_count(&self) -> usize {
        self.document.voices().len()
    }

    /// The bound saved name, if any.
    pub fn filename(&self) -> Option<&str> {
        self.filename.as_deref()
    }

    /// Whether the document has unsaved edits.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Validate every voice with Pyxel.
    pub fn validate(&self) -> Result<(), SfxError> {
        self.document.validate()
    }

    /// Validate one voice with Pyxel, returning Pyxel's exact error.
    pub fn validate_voice_at(&self, index: usize) -> Result<(), String> {
        match self.document.voice(index) {
            Some(text) => validate_voice(text),
            None => Err(format!("no SFX voice at index {index}")),
        }
    }

    /// Replace one voice's text, recording a history step. `coalesce` merges
    /// plain typing/deletion edits into the open typing group; explicit
    /// boundaries (paste, newline, structural edits) pass `false`.
    pub fn edit_voice_text(
        &mut self,
        index: usize,
        text: String,
        coalesce: bool,
    ) -> Result<bool, SfxError> {
        let Some(current) = self.document.voice(index) else {
            return Err(SfxError::VoiceCount {
                message: format!("no SFX voice at index {index}"),
            });
        };
        if current == text {
            return Ok(false);
        }
        self.history.record(&self.document, coalesce);
        let changed = self.document.set_voice(index, text);
        self.dirty = true;
        Ok(changed)
    }

    /// Replace one voice's text as a standalone history step.
    pub fn set_voice_text(&mut self, index: usize, text: String) -> Result<bool, SfxError> {
        self.edit_voice_text(index, text, false)
    }

    /// Close the open typing group so the next typing edit starts a fresh
    /// undo step (focus, voice or file-boundary changes).
    pub fn close_typing_group(&mut self) {
        self.history.close_typing_group();
    }

    /// Append an empty voice; returns its index.
    pub fn add_voice(&mut self) -> Result<usize, SfxError> {
        if self.document.voices().len() >= MAX_VOICES {
            return Err(SfxError::VoiceCount {
                message: format!("SFX supports at most {MAX_VOICES} voices"),
            });
        }
        self.history.record(&self.document, false);
        let index = self.document.add_voice()?;
        self.dirty = true;
        Ok(index)
    }

    /// Remove one voice when more than one remains; returns its old index.
    pub fn remove_voice(&mut self, index: usize) -> Result<usize, SfxError> {
        if self.document.voices().len() <= MIN_VOICES {
            return Err(SfxError::VoiceCount {
                message: format!("SFX must keep at least {MIN_VOICES} voice"),
            });
        }
        if index >= self.document.voices().len() {
            return Err(SfxError::VoiceCount {
                message: format!("no SFX voice at index {index}"),
            });
        }
        self.history.record(&self.document, false);
        let removed = self.document.remove_voice(index)?;
        self.dirty = true;
        Ok(removed)
    }

    /// Undo the last document snapshot. Dirty is cleared only when a filename
    /// is bound and the restored content matches the saved marker.
    pub fn undo(&mut self) -> Result<(), SfxError> {
        let Some(previous) = self.history.undo(&self.document) else {
            return Err(SfxError::History {
                message: "Cannot undo".to_owned(),
            });
        };
        self.document = previous;
        self.refresh_dirty();
        Ok(())
    }

    /// Redo the last undone snapshot under the same dirty rule as undo.
    pub fn redo(&mut self) -> Result<(), SfxError> {
        let Some(next) = self.history.redo(&self.document) else {
            return Err(SfxError::History {
                message: "Cannot redo".to_owned(),
            });
        };
        self.document = next;
        self.refresh_dirty();
        Ok(())
    }

    fn refresh_dirty(&mut self) {
        let matches_saved = self.filename.is_some() && self.saved.as_ref() == Some(&self.document);
        self.dirty = !matches_saved;
    }

    /// Start over as a new untitled clean SFX with one empty voice.
    pub fn new_document(&mut self) {
        self.document = SfxDocument::new();
        self.filename = None;
        self.dirty = false;
        self.saved = None;
        self.history.reset();
    }

    /// Drop the active document state back to a new untitled SFX.
    pub fn close(&mut self) {
        self.new_document();
    }

    /// List saved SFX files in `<workspace>/sfx/`.
    pub fn list(&self) -> Result<Vec<FileEntry>, SfxError> {
        storage::list_sfx(&self.workspace).map_err(|error| SfxError::Io {
            message: format!("cannot list SFX: {error}"),
        })
    }

    /// Open a saved SFX into `workspace`, validating its name, structure and
    /// every voice before returning; the caller's state stays untouched on Err.
    pub fn open(workspace: impl Into<PathBuf>, name: &str) -> Result<Self, SfxError> {
        let mut service = Self::new(workspace);
        service.open_into(name)?;
        Ok(service)
    }

    /// Load `name` into this service. On failure the current document, binding,
    /// dirty flag, saved marker and history are left exactly untouched.
    pub fn open_into(&mut self, name: &str) -> Result<(), SfxError> {
        validate_sfx_name(name)?;
        let document = storage::load_sfx(&storage::sfx_path(&self.workspace, name))?;
        self.saved = Some(document.clone());
        self.document = document;
        self.filename = Some(name.to_owned());
        self.dirty = false;
        self.history.reset();
        Ok(())
    }

    /// Save to the bound filename; validates every voice first. History stays
    /// intact and the saved marker moves to the written content.
    pub fn save(&mut self) -> Result<String, SfxError> {
        let Some(name) = self.filename.clone() else {
            return Err(SfxError::InvalidName {
                message: "untitled SFX has no filename; use Save As".to_owned(),
            });
        };
        self.write_to(&name)?;
        self.mark_saved(&name);
        Ok(name)
    }

    /// Save under `name` and rebind; validates name and every voice before any
    /// write. An existing other file needs `overwrite`.
    pub fn save_as(&mut self, name: &str, overwrite: bool) -> Result<(), SfxError> {
        validate_sfx_name(name)?;
        let path = storage::sfx_path(&self.workspace, name);
        let onto_bound = self
            .filename
            .as_deref()
            .is_some_and(|bound| bound.eq_ignore_ascii_case(name));
        if !onto_bound && path.exists() && !overwrite {
            return Err(SfxError::ConfirmationNeeded {
                message: format!("an SFX named {name} already exists"),
            });
        }
        self.write_to(name)?;
        self.mark_saved(name);
        Ok(())
    }

    fn mark_saved(&mut self, name: &str) {
        self.filename = Some(name.to_owned());
        self.dirty = false;
        self.saved = Some(self.document.clone());
        self.history.close_typing_group();
    }

    fn write_to(&self, name: &str) -> Result<(), SfxError> {
        self.validate()?;
        let path = storage::sfx_path(&self.workspace, name);
        storage::save_sfx(&path, &self.document)
    }
}

fn validate_sfx_name(name: &str) -> Result<(), SfxError> {
    validate_name(name).map_err(|error| SfxError::InvalidName {
        message: error.message().to_owned(),
    })
}
