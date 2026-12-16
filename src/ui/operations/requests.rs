//! The shared operation requests: one enum the UI handlers and the HTTPS API
//! both call. Only families migrated onto the layer have variants; unmigrated
//! UI actions stay direct until their own slice. UI-only view state (tab
//! focus, cursor/selection, dialogs, help) has no variant here by design.

use crate::model::chord::ChordMask;
use crate::model::ids::{PatternId, ToneId};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, Meter};

use super::types::{ConfirmFlags, OperationClass, OverrideField, RegenLane};

/// The shared operation requests.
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
    /// Set free-form song metadata fields; `None` leaves a field unchanged.
    SetSongMetadata {
        title: Option<String>,
        author: Option<String>,
        notes: Option<String>,
    },
    /// Append a new empty pattern to the pool; `name: None` uses the UI's
    /// `Pattern {len + 1}` default.
    NewPattern { name: Option<String> },
    /// Duplicate a pool pattern under a new id with `"*"` appended to its name.
    CopyPattern { pattern_id: PatternId },
    /// Move one pool pattern to `to_index` in pool order.
    MovePattern {
        pattern_id: PatternId,
        to_index: usize,
    },
    /// Flip a generated pattern's stored bass/drums regen row. A hand-made
    /// pattern (no origin) is a no-op.
    ToggleRegenRow {
        pattern_id: PatternId,
        lane: RegenLane,
    },
    /// Set (`Some`) or clear (`None`) a pattern's layout override.
    SetPatternLayout {
        pattern_id: PatternId,
        layout: Option<Layout>,
    },
    /// Write a chord span at `loc`, replacing any span stored there. An
    /// empty pattern grows only its step-0 span.
    SetChordSpan {
        pattern_id: PatternId,
        loc: u8,
        notes: ChordMask,
        base: Option<u8>,
    },
    /// Delete the chord span stored at `loc`. The step-0 span is refused
    /// while other spans remain.
    DeleteChordSpan { pattern_id: PatternId, loc: u8 },
    /// Insert a reference to a pool pattern at arrangement `slot`.
    InsertArrangementReference { pattern_id: PatternId, slot: usize },
    /// Replace the reference at arrangement `slot`. An empty arrangement
    /// inserts at slot 0, exactly like the manual action.
    ReplaceArrangementReference { pattern_id: PatternId, slot: usize },
    /// Duplicate the arrangement slot at `slot` as another reference,
    /// inserted directly after it.
    DuplicateArrangementSlot { slot: usize },
    /// Duplicate the arrangement slot at `slot` as a newly cloned pool
    /// pattern, referenced directly after it.
    DuplicateArrangementSlotAsPattern { slot: usize },
    /// Remove the arrangement slot at `slot`.
    RemoveArrangementSlot { slot: usize },
    /// Swap the arrangement slots at `slot` and `to`.
    MoveArrangementSlot { slot: usize, to: usize },
    /// Set either play-range handle, clamped into the arrangement.
    /// Dirty-marking carve-out: marks dirty, takes no undo snapshot.
    SetPlayRange {
        play_start: Option<usize>,
        play_end: Option<usize>,
    },
    /// Reset the play range to the whole arrangement. Same carve-out as
    /// [`Self::SetPlayRange`].
    ResetPlayRange,
    /// Cycle the song-default tempo by `delta` steps through the allowed
    /// speeds, wrapping at both ends; clears the stored preset.
    CycleSongBpm { delta: i32 },
    /// Write one lane cell's note (pitch, rest, hold or drum key), keeping
    /// its tone/volume/gate controls, exactly like tracker grid entry.
    /// Snapshots only when the note changes.
    SetStepLaneNote {
        pattern_id: PatternId,
        step: usize,
        lane: Lane,
        note: LaneNote,
    },
    /// Reset one lane cell to a fully inherited hold (the tracker's
    /// backspace clear). Snapshots only when the cell differs.
    ClearStepLane {
        pattern_id: PatternId,
        step: usize,
        lane: Lane,
    },
    /// Clear a step's speed/meter/step-denominator overrides (the backspace
    /// clear on the control column). Snapshots only when any is set.
    ClearStepTiming { pattern_id: PatternId, step: usize },
    /// Delete a rectangular step block: clear `lanes` over
    /// `start_step..=end_step`, and the steps' timing overrides too when
    /// `include_timing` (step 0's timing is always preserved). Like the
    /// manual block delete this always snapshots and marks dirty.
    DeleteStepRange {
        pattern_id: PatternId,
        start_step: usize,
        end_step: usize,
        lanes: Vec<Lane>,
        include_timing: bool,
    },
    /// Transpose pitched notes in a step block by `delta`, clamped to
    /// `0..=59`. Carve-out: no undo snapshot, dirty only when a pitch
    /// actually changes, refused while playing.
    TransposeStepRange {
        pattern_id: PatternId,
        start_step: usize,
        end_step: usize,
        lanes: Vec<Lane>,
        delta: i32,
    },
    /// Set/clear a step's timing overrides field by field.
    SetStepTiming {
        pattern_id: PatternId,
        step: usize,
        speed: OverrideField<u16>,
        meter: OverrideField<Meter>,
        step_denominator: OverrideField<u8>,
    },
    /// Set/clear one lane cell's tone/volume/gate overrides field by field.
    SetLaneControls {
        pattern_id: PatternId,
        step: usize,
        lane: Lane,
        tone: OverrideField<ToneId>,
        volume: OverrideField<u8>,
        gate: OverrideField<u8>,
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
            Self::SetSongMetadata { .. }
            | Self::NewPattern { .. }
            | Self::CopyPattern { .. }
            | Self::MovePattern { .. }
            | Self::ToggleRegenRow { .. }
            | Self::SetPatternLayout { .. }
            | Self::SetChordSpan { .. }
            | Self::DeleteChordSpan { .. }
            | Self::InsertArrangementReference { .. }
            | Self::ReplaceArrangementReference { .. }
            | Self::DuplicateArrangementSlot { .. }
            | Self::DuplicateArrangementSlotAsPattern { .. }
            | Self::RemoveArrangementSlot { .. }
            | Self::MoveArrangementSlot { .. }
            | Self::SetPlayRange { .. }
            | Self::ResetPlayRange
            | Self::CycleSongBpm { .. }
            | Self::SetStepLaneNote { .. }
            | Self::ClearStepLane { .. }
            | Self::ClearStepTiming { .. }
            | Self::DeleteStepRange { .. }
            | Self::TransposeStepRange { .. }
            | Self::SetStepTiming { .. }
            | Self::SetLaneControls { .. }
            | Self::RenamePattern { .. }
            | Self::DeletePattern { .. } => OperationClass::DocumentMutation,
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
            Self::SetSongMetadata { .. } => "set_song_metadata",
            Self::NewPattern { .. } => "new_pattern",
            Self::CopyPattern { .. } => "copy_pattern",
            Self::MovePattern { .. } => "move_pattern",
            Self::ToggleRegenRow { .. } => "toggle_regen_row",
            Self::SetPatternLayout { .. } => "set_pattern_layout",
            Self::SetChordSpan { .. } => "set_chord_span",
            Self::DeleteChordSpan { .. } => "delete_chord_span",
            Self::InsertArrangementReference { .. } => "insert_arrangement_reference",
            Self::ReplaceArrangementReference { .. } => "replace_arrangement_reference",
            Self::DuplicateArrangementSlot { .. } => "duplicate_arrangement_slot",
            Self::DuplicateArrangementSlotAsPattern { .. } => {
                "duplicate_arrangement_slot_as_pattern"
            }
            Self::RemoveArrangementSlot { .. } => "remove_arrangement_slot",
            Self::MoveArrangementSlot { .. } => "move_arrangement_slot",
            Self::SetPlayRange { .. } => "set_play_range",
            Self::ResetPlayRange => "reset_play_range",
            Self::CycleSongBpm { .. } => "cycle_song_bpm",
            Self::SetStepLaneNote { .. } => "set_step_lane_note",
            Self::ClearStepLane { .. } => "clear_step_lane",
            Self::ClearStepTiming { .. } => "clear_step_timing",
            Self::DeleteStepRange { .. } => "delete_step_range",
            Self::TransposeStepRange { .. } => "transpose_step_range",
            Self::SetStepTiming { .. } => "set_step_timing",
            Self::SetLaneControls { .. } => "set_lane_controls",
            Self::NewSong { .. } => "new_song",
            Self::OpenSong { .. } => "open_song",
            Self::SaveSong => "save_song",
            Self::SaveSongAs { .. } => "save_song_as",
            Self::RenameSong { .. } => "rename_song",
            Self::DeleteSong { .. } => "delete_song",
        }
    }
}
