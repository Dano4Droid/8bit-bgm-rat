//! The shared operation requests: one enum the UI handlers and the HTTPS API
//! both call. Only families migrated onto the layer have variants; unmigrated
//! UI actions stay direct until their own slice. UI-only view state (tab
//! focus, cursor/selection, dialogs, help) has no variant here by design.

use crate::generator::{FreezeToken, Timing};
use crate::model::chord::{ChordEntry, ChordMask, Role};
use crate::model::drum::DrumRow;
use crate::model::ids::{ChordId, PatternId, ToneId};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::rhythm::RhythmCell;
use crate::model::song::{GeneratorParams, SongGenerator};
use crate::model::step::{Lane, Meter};

use super::types::{
    ConfirmFlags, GeneratorUpdateFields, InstrumentFields, LibraryKind, OverrideField,
    PresetFields, RegenLane, RegenOverrides, ToneFields,
};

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
    /// Set either play-range handle, clamped into the arrangement. Takes no
    /// undo snapshot; marks dirty and summarises only when the range changes.
    SetPlayRange {
        play_start: Option<usize>,
        play_end: Option<usize>,
    },
    /// Reset the play range to the whole arrangement. Same contract as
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
    /// Read the open song's whole embedded library (read family). With no
    /// song open it reads the built-in library the Library tab shows.
    GetLibrary,
    /// Read the open song's generator block (read family).
    GetSongGenerator,
    /// Read the open song's duration over its play range (read family).
    GetSongDuration,
    /// Read the open song's arrangement diagnostics (read family).
    AnalyzeSong,
    /// Append a new item with the Library page's own defaults to `kind`.
    AddLibraryItem { kind: LibraryKind },
    /// Clone the item `id` of `kind` under a fresh id, named `"<name> copy"`.
    CopyLibraryItem { kind: LibraryKind, id: u32 },
    /// Delete the item `id` of `kind`. Referenced items refuse with the
    /// Library page's blocker message; chord progressions refuse while the
    /// pattern pool is non-empty.
    DeleteLibraryItem { kind: LibraryKind, id: u32 },
    /// Move the item `id` of `kind` to `to_index` in list order.
    MoveLibraryItem {
        kind: LibraryKind,
        id: u32,
        to_index: usize,
    },
    /// Rename the item `id` of `kind`.
    RenameLibraryItem {
        kind: LibraryKind,
        id: u32,
        name: String,
    },
    /// Restore the built-in library items, keeping custom items.
    ResetLibrary,
    /// Set fields of the preset `id`; `None` fields stay unchanged.
    UpdatePreset { id: u32, fields: PresetFields },
    /// Set fields of the tone `id`; `None` fields stay unchanged.
    UpdateTone { id: u32, fields: ToneFields },
    /// Set fields of the instrument `id`; `None` fields stay unchanged.
    UpdateInstrument { id: u32, fields: InstrumentFields },
    /// Partially update the song generator block; absent fields (and
    /// `null` outside `preset`) stay unchanged.
    UpdateGenerator { fields: GeneratorUpdateFields },
    /// Write one bass cell (`value` `None` is a hold).
    SetBassCell {
        id: u32,
        final_row: bool,
        column: usize,
        value: Option<u8>,
    },
    /// Copy a bass pattern's basic row over its final row.
    CopyBassBasicToFinal { id: u32 },
    /// Write one drum cell (`value` `None` is a hold).
    SetDrumCell {
        id: u32,
        final_row: bool,
        column: usize,
        value: Option<u8>,
    },
    /// Replace both drum rows of one drum pattern.
    SetDrumRows {
        id: u32,
        basic: DrumRow,
        final_row: DrumRow,
    },
    /// Write one rhythm cell.
    SetRhythmCell {
        id: u32,
        column: usize,
        cell: RhythmCell,
    },
    /// Set a chord progression's `bars` (the bars-row commit rules).
    SetChordBars { id: u32, bars: u16 },
    /// Create a whole chord progression in one atomic call: `name`, `bars`
    /// and ordered `entries` (notes masks or earlier-entry repeats).
    CreateChordProgression {
        name: String,
        bars: u16,
        entries: Vec<ChordEntry>,
    },
    /// Append a progression entry after the bar holding entry `at_index`,
    /// exactly like the Chords page's add-entry key.
    AddChordEntry { id: u32, at_index: usize },
    /// Delete entry `index` of a chord progression.
    DeleteChordEntry { id: u32, index: usize },
    /// Move entry `index` of a chord progression to step `loc`.
    SetChordEntryLoc { id: u32, index: usize, loc: u16 },
    /// Flip entry `index` between a notes mask and a repeat of entry 0.
    ToggleChordEntryKind { id: u32, index: usize },
    /// Point repeat entry `index` at entry `target`. Carve-out: marks
    /// dirty, takes no undo snapshot.
    SetChordEntryRepeat {
        id: u32,
        index: usize,
        target: usize,
    },
    /// Set one cell role of entry `index`'s notes mask.
    SetChordEntryRole {
        id: u32,
        index: usize,
        cell: usize,
        role: Role,
    },
    /// Replace entry `index`'s whole notes mask in one call.
    SetChordEntryMask {
        id: u32,
        index: usize,
        notes: ChordMask,
    },
    /// Generate a whole song and commit the block as the song defaults.
    /// `None` resolves at execution to the open song's stored generator
    /// block (the one `get_song_generator` reads), so `update_generator`
    /// can configure a generation without a read-and-resend round trip.
    /// Over a non-empty pool the call needs `flags.confirm`.
    GenerateSong {
        generator: Option<SongGenerator>,
        flags: ConfirmFlags,
    },
    /// Generate one bar into a new pool pattern. `pool_index` and
    /// `arrangement_slot` default to appending at the ends.
    GeneratePattern {
        seed: u64,
        pattern_chord: ChordId,
        pattern_entry: usize,
        params: GeneratorParams,
        timing: Timing,
        pool_index: Option<usize>,
        arrangement_slot: Option<usize>,
    },
    /// Regenerate pattern `pattern_id` from its stored spans and origin
    /// settings, optionally layering the overlay's melody fields over them.
    /// `seed` requests an explicit candidate seed verbatim; `dry_run` previews
    /// the candidate without touching the live document or view state.
    RegeneratePattern {
        pattern_id: PatternId,
        keep_seed: bool,
        seed: Option<u64>,
        dry_run: bool,
        overrides: Option<RegenOverrides>,
        freeze: Vec<FreezeToken>,
    },
    /// Regenerate one arrangement occurrence at `slot` with the same payload
    /// as [`Self::RegeneratePattern`]. A pattern referenced only by that slot
    /// regenerates in place; a shared pattern appends a `*` variant and
    /// repoints only this slot. `dry_run` previews without side effects.
    RegenerateArrangementSlot {
        slot: usize,
        keep_seed: bool,
        seed: Option<u64>,
        dry_run: bool,
        overrides: Option<RegenOverrides>,
        freeze: Vec<FreezeToken>,
    },
    /// Keep a pattern's melody and re-roll its accompaniment.
    RebuildPattern { pattern_id: PatternId },
    /// Commit a transpose: with `keep_notes`, shift the target's pitches in
    /// place. `pattern_id: None` targets the song's distinct arrangement
    /// patterns. Carve-out: dirty, no undo snapshot.
    CommitTranspose {
        transpose: i8,
        keep_notes: bool,
        pattern_id: Option<PatternId>,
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
    /// Start (or restart) song playback from the play range (app-state).
    StartSongPlayback,
    /// Start (or restart) the tracker's one-pattern loop (app-state).
    StartTrackerPlayback,
    /// Stop whatever transport is running (app-state).
    StopPlayback,
    /// Read the transport kind and the song's stored looping flag (read).
    GetPlayback,
    /// Set the song's loop flag. Carve-out: marks dirty, takes no undo
    /// snapshot, summarises only on an actual change (document mutation).
    SetSongLooping { looping: bool },
    /// Read the app settings: the input octave (read).
    GetSettings,
    /// Read the open song's whole document with its saved-file binding
    /// and dirty flag (read).
    GetSong,
    /// Set and persist the input octave (app-state).
    SetInputOctave { input_octave: u8 },
    /// List every template file with its library counts (read).
    ListTemplates,
    /// Create a template holding the built-in library snapshot. Onto an
    /// existing name the call needs `flags.overwrite`.
    CreateTemplate { name: String, flags: ConfirmFlags },
    /// Rename the template file `name` to `new_name`. Onto an existing
    /// target the call needs `flags.overwrite`.
    RenameTemplate {
        name: String,
        new_name: String,
        flags: ConfirmFlags,
    },
    /// Delete the template file `name`. Always requires `flags.confirm`.
    DeleteTemplate { name: String, flags: ConfirmFlags },
    /// Write the open song's library over template `name`. Onto an
    /// existing target the call needs `flags.overwrite`.
    SaveTemplateFromSong { name: String, flags: ConfirmFlags },
    /// Apply template `name`'s library to the open song (one undo
    /// snapshot, dirty), after the locked-chord and reference checks.
    ApplyTemplate { name: String },
    /// Compile the open song and atomically write `export/music.json`.
    /// No undo snapshot, does not dirty, summarises on success.
    ExportSong,
    /// Run an ordered list of document-mutation operations atomically: each
    /// entry is parsed up front and executed in order on an isolated
    /// transaction copy, committed with one snapshot only when the song
    /// actually changed. See [`super::batch`].
    ApplyOps { ops: Vec<OperationRequest> },
    /// Undo the last snapshot-producing operation over the GUI
    /// whole-song snapshot stack (document mutation; guards in
    /// [`super::undo_ops`] refuse empty stacks and running playback
    /// before delegating to the GUI method).
    Undo,
    /// Reapply the last undone operation (same family and guards as
    /// [`Self::Undo`]).
    Redo,
}
