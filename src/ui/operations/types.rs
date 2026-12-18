//! Typed operation errors, classification and confirm flags shared by every
//! operation family. The request and output enums themselves live in
//! [`super::requests`] and [`super::outputs`] so each family slice stays
//! within the file-size ceiling.

use thiserror::Error;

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

/// Who originated an operation execution. Only API-originated mutations
/// executed during an active chat run record history summaries; UI
/// handlers and tests execute through the manual origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OperationOrigin {
    /// Received through the HTTPS API drain on behalf of the agent run.
    Api,
    /// A UI handler, a test, or any other manual caller.
    Ui,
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

    /// The `confirm` flag supplied, as a confirmed UI dialog or API caller gives it.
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
    /// A batch entry's failure: the original code with the batch's
    /// index-prefixed message (`op <i> (<name>) failed: <message>`).
    #[error("{message}")]
    BatchEntryFailed { code: &'static str, message: String },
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
            Self::BatchEntryFailed { message, .. } => message.clone(),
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
            Self::BatchEntryFailed { code, .. } => code,
        }
    }

    /// Re-express this failure as a batch entry failure at 0-based `index`
    /// under operation `name`, preserving the original code and message.
    pub(crate) fn for_batch_entry(self, index: usize, name: &str) -> Self {
        Self::BatchEntryFailed {
            code: self.code(),
            message: format!("op {index} ({name}) failed: {}", self.message()),
        }
    }
}

/// One override field of a step or lane cell: leave it inherited, set it, or
/// clear it back to inherited. The params popup adjusts one field at a time;
/// the API sets any combination in one operation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverrideField<T> {
    /// Keep the stored value exactly as it is.
    #[default]
    Unchanged,
    /// Store this value.
    Set(T),
    /// Clear the stored value so the field inherits again.
    Clear,
}

/// The lane whose stored regen row a toggle flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegenLane {
    /// The bass row choice.
    Bass,
    /// The drums row choice.
    Drums,
}

impl RegenLane {
    /// The stable lowercase API/UI name of the lane.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bass => "bass",
            Self::Drums => "drums",
        }
    }
}

/// One of the song's seven embedded libraries. API callers name it with
/// [`Self::name`]; UI handlers map their sub-page onto it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Presets,
    Chords,
    Bass,
    Drums,
    Rhythms,
    Tones,
    Instruments,
}

impl LibraryKind {
    /// The stable plural API name of the library.
    pub fn name(self) -> &'static str {
        match self {
            Self::Presets => "presets",
            Self::Chords => "chords",
            Self::Bass => "bass",
            Self::Drums => "drums",
            Self::Rhythms => "rhythms",
            Self::Tones => "tones",
            Self::Instruments => "instruments",
        }
    }
}
/// The preset fields an update may set; `None` leaves a field unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PresetFields {
    pub speed: Option<u16>,
    pub chord: Option<u32>,
    pub bass: Option<u32>,
    pub bass_quantize: Option<u8>,
    pub drums: Option<u32>,
    pub melo_tone: Option<u32>,
    pub sub_tone: Option<u32>,
    pub melo_lowest_note: Option<u8>,
    pub melo_density: Option<u8>,
    pub melo_use16: Option<bool>,
    pub layout: Option<crate::model::layout::Layout>,
}

/// The song-generator fields a partial update may set. `None` leaves a
/// field unchanged (absent or `null` in the payload), while `preset` is
/// triple-state through [`OverrideField`]: kept, cleared, or set. Naming
/// other fields never clears `preset` — the payload means exactly what
/// it says, unlike the GUI form.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GeneratorUpdateFields {
    pub preset: OverrideField<u32>,
    pub seed: Option<u64>,
    pub bars: Option<u16>,
    pub share_identical: Option<bool>,
    pub speed: Option<u16>,
    pub meter: Option<crate::model::step::Meter>,
    pub step: Option<u8>,
    pub chord: Option<u32>,
    pub bass: Option<u32>,
    pub bass_quantize: Option<u8>,
    pub bass_final_bar: Option<u16>,
    pub drums: Option<u32>,
    pub drums_final_bar: Option<u16>,
    pub melo_tone: Option<u32>,
    pub sub_tone: Option<u32>,
    pub melo_lowest_note: Option<u8>,
    pub melo_density: Option<u8>,
    pub melo_use16: Option<bool>,
    pub transpose: Option<i8>,
    pub layout: Option<crate::model::layout::Layout>,
}

/// The tone fields an update may set; `None` leaves a field unchanged. The
/// name rides along because the tracker tone editor edits it in place; the
/// Library page's name row uses the rename operation instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToneFields {
    pub name: Option<String>,
    pub wave: Option<crate::model::tone::Wave>,
    pub attack: Option<u8>,
    pub decay: Option<u8>,
    pub sustain: Option<u8>,
    pub release: Option<u8>,
    pub vibrato: Option<u8>,
}

/// The instrument fields an update may set; `None` leaves a field unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstrumentFields {
    pub key: Option<u8>,
    pub abbr: Option<String>,
    pub name: Option<String>,
    pub wave: Option<crate::model::tone::Wave>,
    pub notes: Option<Vec<u8>>,
    pub decay: Option<u8>,
    pub sustain: Option<u8>,
    pub velocity: Option<u8>,
}

/// Partial generator settings and row choices layered over a pattern's stored
/// origin params (or current generator values for origin-less patterns) when
/// it regenerates. `None` leaves a field at its baseline value; there is no
/// way to clear a field back to a default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegenOverrides {
    pub bass: Option<u32>,
    pub drums: Option<u32>,
    pub bass_quantize: Option<u8>,
    pub melo_tone: Option<u32>,
    pub sub_tone: Option<u32>,
    pub melo_lowest_note: Option<u8>,
    pub melo_density: Option<u8>,
    pub melo_use16: Option<bool>,
    pub transpose: Option<i8>,
    pub layout: Option<crate::model::layout::Layout>,
    pub bass_row: Option<crate::model::song::RowChoice>,
    pub drums_row: Option<crate::model::song::RowChoice>,
}
