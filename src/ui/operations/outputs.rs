//! The typed result of one operation. Reads carry data; mutations carry the
//! facts a handler or summary needs, never UI-only state (selection, cursor
//! movement and status text stay in the calling handler).

use crate::model::chord::Role;
use crate::model::drum::DrumRow;
use crate::model::ids::{PatternId, ToneId};
use crate::model::instrument::Instrument;
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::melody::CandidateStats;
use crate::model::note::LaneNote;
use crate::model::preset::Preset;
use crate::model::rhythm::RhythmCell;
use crate::model::song::{RowChoice, SongGenerator};
use crate::model::step::{Lane, Meter};
use crate::model::tone::Tone;

use super::super::songs::SongRow;
use super::outputs_app::AppOutput;
use super::outputs_file::FileOutput;
use super::song_analysis::SongAnalysis;
use super::song_duration::SongDurationFacts;
use super::types::{LibraryKind, RegenLane};

/// The typed result of one operation.
#[derive(Debug, Clone, PartialEq)]
pub enum OperationOutput {
    SongList(Vec<SongRow>),
    PatternRenamed {
        pattern_id: PatternId,
        previous_name: String,
        name: String,
        changed: bool,
    },
    PatternDeleted {
        pattern_id: PatternId,
        name: String,
        removed_slots: usize,
    },
    SongMetadataUpdated {
        title: String,
        author: String,
        notes: String,
        changed: bool,
    },
    PatternCreated {
        pattern_id: PatternId,
        name: String,
    },
    /// A pool pattern was cloned under a new id.
    PatternCopied {
        pattern_id: PatternId,
        source_pattern_id: PatternId,
        name: String,
        source_name: String,
    },
    /// A pool pattern moved in pool order; `changed` is false for a
    /// same-index no-op.
    PatternMoved {
        pattern_id: PatternId,
        name: String,
        from: usize,
        to: usize,
        changed: bool,
    },
    /// A pattern's stored regen row flipped; `changed` is false (and `row`
    /// `None`) for a hand-made pattern with no origin.
    PatternRegenRowToggled {
        pattern_id: PatternId,
        name: String,
        lane: RegenLane,
        row: Option<RowChoice>,
        changed: bool,
    },
    /// A pattern's layout override was set or cleared.
    PatternLayoutUpdated {
        pattern_id: PatternId,
        name: String,
        layout: Option<Layout>,
        changed: bool,
    },
    /// A chord span was written at `loc` (an empty pattern grows only step 0).
    ChordSpanSet {
        pattern_id: PatternId,
        name: String,
        loc: u8,
        updated: bool,
        changed: bool,
    },
    /// A chord span was deleted.
    ChordSpanDeleted {
        pattern_id: PatternId,
        name: String,
        loc: u8,
    },
    /// A pool pattern reference was inserted into the arrangement.
    ArrangementReferenceInserted {
        pattern_id: PatternId,
        name: String,
        slot: usize,
    },
    /// An arrangement reference was replaced (`changed` false on a no-op).
    ArrangementReferenceReplaced {
        pattern_id: PatternId,
        name: String,
        slot: usize,
        previous_pattern_id: Option<PatternId>,
        inserted: bool,
        changed: bool,
    },
    /// An arrangement slot was duplicated as a reference after `source_slot`.
    ArrangementSlotDuplicated {
        pattern_id: PatternId,
        name: String,
        source_slot: usize,
        slot: usize,
    },
    /// An arrangement slot was duplicated as a newly cloned pool pattern,
    /// referenced at `slot` after `source_slot`.
    ArrangementSlotDuplicatedAsPattern {
        pattern_id: PatternId,
        name: String,
        source_pattern_id: PatternId,
        source_slot: usize,
        slot: usize,
    },
    /// An arrangement slot was removed.
    ArrangementSlotRemoved {
        slot: usize,
        pattern_id: PatternId,
        name: String,
    },
    /// Two arrangement slots swapped; `changed` is false for a same-slot
    /// no-op.
    ArrangementSlotMoved {
        slot: usize,
        to: usize,
        pattern_id: PatternId,
        name: String,
        changed: bool,
    },
    /// The play range after a set/reset; `changed` is false when the range
    /// already held these handles.
    PlayRangeUpdated {
        play_start: usize,
        play_end: usize,
        changed: bool,
    },
    /// The song-default tempo after a cycle step.
    SongBpmCycled {
        previous_speed: u16,
        speed: u16,
        bpm: u16,
        previous_bpm: u16,
    },
    /// One lane cell's note after a grid-style write; `changed` is false
    /// when the cell already held that note.
    StepLaneNoteSet {
        pattern_id: PatternId,
        name: String,
        step: usize,
        lane: Lane,
        note: LaneNote,
        changed: bool,
    },
    /// One lane cell after a whole-cell clear to hold.
    StepLaneCleared {
        pattern_id: PatternId,
        name: String,
        step: usize,
        lane: Lane,
        changed: bool,
    },
    /// A step's timing overrides after a clear.
    StepTimingCleared {
        pattern_id: PatternId,
        name: String,
        step: usize,
        changed: bool,
    },
    /// A rectangular step block after deletion.
    StepRangeDeleted {
        pattern_id: PatternId,
        name: String,
        start_step: usize,
        end_step: usize,
        lanes: Vec<Lane>,
        include_timing: bool,
    },
    /// A step block after transposition; `changed_count` is how many
    /// pitches actually moved (clamping can leave a pitch unchanged).
    StepRangeTransposed {
        pattern_id: PatternId,
        name: String,
        start_step: usize,
        end_step: usize,
        lanes: Vec<Lane>,
        delta: i32,
        changed_count: usize,
    },
    /// A step's timing overrides after a field-wise update (resulting values).
    StepTimingUpdated {
        pattern_id: PatternId,
        name: String,
        step: usize,
        speed: Option<u16>,
        meter: Option<Meter>,
        step_denominator: Option<u8>,
        changed: bool,
    },
    /// One lane cell's controls after a field-wise update (resulting values).
    LaneControlsUpdated {
        pattern_id: PatternId,
        name: String,
        step: usize,
        lane: Lane,
        tone: Option<ToneId>,
        volume: Option<u8>,
        gate: Option<u8>,
        changed: bool,
    },
    LibrarySnapshot(Library),
    SongGeneratorSnapshot {
        generator: SongGenerator,
        bpm: u16,
    },
    /// The open song's tempo defaults and compiled play-range length.
    SongDuration(SongDurationFacts),
    /// The open song's side-effect-free arrangement diagnostics.
    SongAnalyzed(SongAnalysis),
    LibraryItemAdded {
        kind: LibraryKind,
        id: u32,
        name: String,
        index: usize,
    },
    LibraryItemCopied {
        kind: LibraryKind,
        id: u32,
        source_id: u32,
        name: String,
        source_name: String,
        index: usize,
    },
    LibraryItemDeleted {
        kind: LibraryKind,
        id: u32,
        name: String,
        index: usize,
    },
    LibraryItemMoved {
        kind: LibraryKind,
        id: u32,
        name: String,
        from: usize,
        to: usize,
        changed: bool,
    },
    LibraryItemRenamed {
        kind: LibraryKind,
        id: u32,
        previous_name: String,
        name: String,
        changed: bool,
    },
    LibraryReset,
    PresetUpdated {
        preset: Preset,
        changed: bool,
    },
    GeneratorUpdated {
        generator: SongGenerator,
        changed: bool,
    },
    ToneUpdated {
        tone: Tone,
        changed: bool,
    },
    InstrumentUpdated {
        instrument: Instrument,
        changed: bool,
    },
    BassCellSet {
        id: u32,
        name: String,
        final_row: bool,
        column: usize,
        value: Option<u8>,
        changed: bool,
    },
    BassBasicCopied {
        id: u32,
        name: String,
        changed: bool,
    },
    DrumCellSet {
        id: u32,
        name: String,
        final_row: bool,
        column: usize,
        value: Option<u8>,
        changed: bool,
    },
    DrumRowsSet {
        id: u32,
        name: String,
        basic: DrumRow,
        final_row: DrumRow,
        changed: bool,
    },
    RhythmCellSet {
        id: u32,
        name: String,
        column: usize,
        cell: RhythmCell,
        changed: bool,
    },
    ChordBarsSet {
        id: u32,
        name: String,
        bars: u16,
        changed: bool,
    },
    ChordEntryAdded {
        id: u32,
        name: String,
        index: usize,
    },
    ChordEntryDeleted {
        id: u32,
        name: String,
        index: usize,
    },
    ChordEntryLocSet {
        id: u32,
        name: String,
        index: usize,
        loc: u16,
        changed: bool,
    },
    ChordEntryKindToggled {
        id: u32,
        name: String,
        index: usize,
        to_repeat: bool,
    },
    ChordEntryRepeatSet {
        id: u32,
        name: String,
        index: usize,
        target: usize,
        changed: bool,
    },
    ChordEntryRoleSet {
        id: u32,
        name: String,
        index: usize,
        cell: usize,
        role: Role,
        changed: bool,
    },
    ChordEntryMaskSet {
        id: u32,
        name: String,
        index: usize,
        changed: bool,
    },
    SongGenerated {
        patterns: usize,
        bars: u16,
        warnings: Vec<String>,
    },
    PatternGenerated {
        pattern_id: PatternId,
        name: String,
        pool_index: usize,
        arrangement_slot: usize,
    },
    PatternRegenerated {
        pattern_id: PatternId,
        name: String,
        seed: u64,
        keep_seed: bool,
        /// The whole-candidate facts, echoed so the caller sees the numbers
        /// the preview of the same seed promised.
        candidate: CandidateStats,
    },
    /// A dry-run regeneration candidate with no live side effects.
    PatternRegenerationPreviewed {
        pattern_id: PatternId,
        name: String,
        seed: u64,
        candidate: CandidateStats,
    },
    /// One arrangement slot was regenerated in place or as a cloned variant.
    ArrangementSlotRegenerated {
        slot: usize,
        pattern_id: PatternId,
        source_pattern_id: PatternId,
        cloned: bool,
        name: String,
        seed: u64,
        keep_seed: bool,
        /// The whole-candidate facts, echoed so the caller sees the numbers
        /// the preview of the same seed promised.
        candidate: CandidateStats,
    },
    /// A dry-run arrangement-slot candidate with no live side effects.
    ArrangementSlotRegenerationPreviewed {
        slot: usize,
        source_pattern_id: PatternId,
        seed: u64,
        candidate: CandidateStats,
    },
    PatternRebuilt {
        pattern_id: PatternId,
        name: String,
    },
    TransposeCommitted {
        transpose: i8,
        pattern_id: Option<PatternId>,
        shifted_patterns: usize,
        changed: bool,
    },
    /// A song-file operation result (new/open/save/save-as/rename/delete).
    File(FileOutput),
    /// A playback/settings/template/export result (ticket 07 family).
    App(AppOutput),
    /// An `apply_ops` batch: every inner result in entry order.
    OperationsApplied {
        results: Vec<OperationOutput>,
    },
}
