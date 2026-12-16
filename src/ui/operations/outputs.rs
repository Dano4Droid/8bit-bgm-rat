//! The typed result of one operation. Reads carry data; mutations carry the
//! facts a handler or summary needs, never UI-only state (selection, cursor
//! movement and status text stay in the calling handler).

use crate::model::ids::{PatternId, ToneId};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::RowChoice;
use crate::model::step::{Lane, Meter};

use super::super::songs::SongRow;
use super::types::RegenLane;

/// The typed result of one operation.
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
    /// A song metadata update; `changed` is false when every field already
    /// held the requested value.
    SongMetadataUpdated {
        title: String,
        author: String,
        notes: String,
        changed: bool,
    },
    /// A new empty pattern joined the pool.
    PatternCreated { pattern_id: PatternId, name: String },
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
    /// A chord span was written; `loc` is where it actually landed (an empty
    /// pattern grows only step 0) and `updated` distinguishes replacing a
    /// stored span from adding a new one.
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
    /// An arrangement reference was replaced (or inserted into an empty
    /// arrangement); `changed` is false for a same-pattern no-op.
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
