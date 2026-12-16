//! The concise history summary for each operation output. Kept apart from
//! the output enum so neither file becomes a dumping ground.

use crate::model::note::LaneNote;
use crate::model::song::RowChoice;

use super::outputs::OperationOutput;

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
            Self::SongMetadataUpdated { changed, .. } => {
                changed.then(|| "Updated song metadata".to_owned())
            }
            Self::PatternCreated { name, .. } => Some(format!("Created pattern \"{name}\"")),
            Self::PatternCopied {
                name, source_name, ..
            } => Some(format!("Copied pattern \"{source_name}\" to \"{name}\"")),
            Self::PatternMoved {
                name,
                from,
                to,
                changed,
                ..
            } => changed.then(|| format!("Moved pattern \"{name}\" from {from} to {to}")),
            Self::PatternRegenRowToggled {
                name,
                lane,
                row,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set {} regen row of pattern \"{name}\" to {}",
                    lane.name(),
                    row_label(*row)
                )
            }),
            Self::PatternLayoutUpdated {
                name,
                layout,
                changed,
                ..
            } => changed.then(|| match layout {
                Some(_) => format!("Set layout of pattern \"{name}\""),
                None => format!("Cleared layout of pattern \"{name}\""),
            }),
            Self::ChordSpanSet {
                name,
                loc,
                updated,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "{} chord span at step {loc} of pattern \"{name}\"",
                    if *updated { "Updated" } else { "Set" }
                )
            }),
            Self::ChordSpanDeleted { name, loc, .. } => Some(format!(
                "Deleted chord span at step {loc} of pattern \"{name}\""
            )),
            Self::ArrangementReferenceInserted { name, slot, .. } => Some(format!(
                "Inserted pattern \"{name}\" at arrangement slot {slot}"
            )),
            Self::ArrangementReferenceReplaced {
                name,
                slot,
                previous_pattern_id,
                inserted,
                changed,
                ..
            } => changed.then(|| {
                if *inserted {
                    format!("Inserted pattern \"{name}\" at arrangement slot {slot}")
                } else {
                    format!(
                        "Replaced arrangement slot {slot} (was pattern {}) with \"{name}\"",
                        previous_pattern_id.unwrap_or(0)
                    )
                }
            }),
            Self::ArrangementSlotDuplicated {
                name, source_slot, ..
            } => Some(format!(
                "Duplicated arrangement slot {source_slot} (pattern \"{name}\")"
            )),
            Self::ArrangementSlotDuplicatedAsPattern {
                name, source_slot, ..
            } => Some(format!(
                "Duplicated arrangement slot {source_slot} as pattern \"{name}\""
            )),
            Self::ArrangementSlotRemoved { slot, name, .. } => Some(format!(
                "Removed arrangement slot {slot} (pattern \"{name}\")"
            )),
            Self::ArrangementSlotMoved {
                slot,
                to,
                name,
                changed,
                ..
            } => changed
                .then(|| format!("Moved arrangement slot {slot} to {to} (pattern \"{name}\")")),
            Self::PlayRangeUpdated {
                play_start,
                play_end,
                changed,
            } => changed.then(|| format!("Set play range {play_start}-{play_end}")),
            Self::SongBpmCycled { bpm, .. } => Some(format!("Set song BPM to {bpm}")),
            Self::StepLaneNoteSet {
                name,
                step,
                lane,
                note,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set {} step {step} of pattern \"{name}\" to {}",
                    lane.name(),
                    note_description(*note)
                )
            }),
            Self::StepLaneCleared {
                name,
                step,
                lane,
                changed,
                ..
            } => changed
                .then(|| format!("Cleared {} step {step} of pattern \"{name}\"", lane.name())),
            Self::StepTimingCleared {
                name,
                step,
                changed,
                ..
            } => changed.then(|| format!("Cleared timing of step {step} of pattern \"{name}\"")),
            Self::StepRangeDeleted {
                name,
                start_step,
                end_step,
                include_timing,
                ..
            } => Some(format!(
                "Deleted steps {start_step}-{end_step} of pattern \"{name}\"{}",
                if *include_timing { " and timing" } else { "" }
            )),
            Self::StepRangeTransposed {
                name,
                start_step,
                end_step,
                delta,
                changed_count,
                ..
            } => (*changed_count > 0).then(|| {
                format!(
                    "Transposed steps {start_step}-{end_step} of pattern \"{name}\" by {delta:+}"
                )
            }),
            Self::StepTimingUpdated {
                name,
                step,
                changed,
                ..
            } => changed.then(|| format!("Set timing of step {step} of pattern \"{name}\"")),
            Self::LaneControlsUpdated {
                name,
                step,
                lane,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set {} controls at step {step} of pattern \"{name}\"",
                    lane.name()
                )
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

fn note_description(note: LaneNote) -> String {
    match note {
        LaneNote::Hold => "hold".to_owned(),
        LaneNote::Rest => "rest".to_owned(),
        LaneNote::Pitch(pitch) => format!("pitch {pitch}"),
        LaneNote::DrumKey(key) => format!("drum {}", key.json()),
    }
}

fn row_label(row: Option<RowChoice>) -> &'static str {
    match row {
        Some(RowChoice::Final) => "final",
        _ => "basic",
    }
}
