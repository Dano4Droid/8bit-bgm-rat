//! UI-independent SFX document service.
//!
//! Owns the working document, its saved-file binding and dirty flag, and the
//! workspace storage operations (list, open, save, save-as, close). The later
//! AI API wraps this same seam; nothing here knows about music models, the
//! tracker, the generator or the UI.

use std::path::PathBuf;

use crate::storage::FileEntry;

use super::document::{SfxDocument, validate_voice};
use super::error::SfxError;
use super::storage::{self, validate_name};

/// The active SFX document and its workspace binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxService {
    workspace: PathBuf,
    document: SfxDocument,
    filename: Option<String>,
    dirty: bool,
}

impl SfxService {
    /// A new untitled, clean SFX with one empty voice.
    pub fn new(workspace: impl Into<PathBuf>) -> Self {
        Self {
            workspace: workspace.into(),
            document: SfxDocument::new(),
            filename: None,
            dirty: false,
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

    /// Replace one voice's text; marks dirty only on an actual change.
    pub fn set_voice_text(&mut self, index: usize, text: String) -> Result<bool, SfxError> {
        if index >= self.document.voices().len() {
            return Err(SfxError::VoiceCount {
                message: format!("no SFX voice at index {index}"),
            });
        }
        let changed = self.document.set_voice(index, text);
        if changed {
            self.dirty = true;
        }
        Ok(changed)
    }

    /// Append an empty voice; returns its index.
    pub fn add_voice(&mut self) -> Result<usize, SfxError> {
        let index = self.document.add_voice()?;
        self.dirty = true;
        Ok(index)
    }

    /// Remove one voice when more than one remains; returns its old index.
    pub fn remove_voice(&mut self, index: usize) -> Result<usize, SfxError> {
        let removed = self.document.remove_voice(index)?;
        self.dirty = true;
        Ok(removed)
    }

    /// Start over as a new untitled clean SFX with one empty voice.
    pub fn new_document(&mut self) {
        self.document = SfxDocument::new();
        self.filename = None;
        self.dirty = false;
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

    /// Load `name` into this service. On failure the current document, binding
    /// and dirty flag are left exactly untouched.
    pub fn open_into(&mut self, name: &str) -> Result<(), SfxError> {
        validate_sfx_name(name)?;
        let document = storage::load_sfx(&storage::sfx_path(&self.workspace, name))?;
        self.document = document;
        self.filename = Some(name.to_owned());
        self.dirty = false;
        Ok(())
    }

    /// Save to the bound filename; validates every voice first.
    pub fn save(&mut self) -> Result<String, SfxError> {
        let Some(name) = self.filename.clone() else {
            return Err(SfxError::InvalidName {
                message: "untitled SFX has no filename; use Save As".to_owned(),
            });
        };
        self.write_to(&name)?;
        self.dirty = false;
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
        self.filename = Some(name.to_owned());
        self.dirty = false;
        Ok(())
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
