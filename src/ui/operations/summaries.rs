//! The concise history summary for each operation output. Kept apart from
//! the output enum so neither file becomes a dumping ground.

use crate::model::note::LaneNote;
use crate::model::song::RowChoice;

use super::outputs::OperationOutput;
use super::types::LibraryKind;

fn kind_singular(kind: LibraryKind) -> &'static str {
    match kind {
        LibraryKind::Presets => "preset",
        LibraryKind::Chords => "chord progression",
        LibraryKind::Bass => "bass pattern",
        LibraryKind::Drums => "drum pattern",
        LibraryKind::Rhythms => "rhythm",
        LibraryKind::Tones => "tone",
        LibraryKind::Instruments => "instrument",
    }
}

fn bass_value(value: Option<u8>) -> String {
    value.map_or_else(|| "hold".to_owned(), |value| value.to_string())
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
            Self::LibrarySnapshot(_) | Self::SongGeneratorSnapshot(_) => None,
            Self::LibraryItemAdded { kind, name, .. } => {
                Some(format!("Added {} \"{name}\"", kind_singular(*kind)))
            }
            Self::LibraryItemCopied {
                kind,
                name,
                source_name,
                ..
            } => Some(format!(
                "Copied {} \"{source_name}\" to \"{name}\"",
                kind_singular(*kind)
            )),
            Self::LibraryItemDeleted { kind, name, .. } => {
                Some(format!("Deleted {} \"{name}\"", kind_singular(*kind)))
            }
            Self::LibraryItemMoved {
                kind,
                name,
                from,
                to,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Moved {} \"{name}\" from {from} to {to}",
                    kind_singular(*kind)
                )
            }),
            Self::LibraryItemRenamed {
                kind,
                name,
                changed,
                ..
            } => changed.then(|| format!("Renamed {} \"{name}\"", kind_singular(*kind))),
            Self::LibraryReset => Some("Reset library to built-ins".to_owned()),
            Self::PresetUpdated { preset, changed } => {
                changed.then(|| format!("Updated preset \"{}\"", preset.name))
            }
            Self::ToneUpdated { tone, changed } => {
                changed.then(|| format!("Updated tone \"{}\"", tone.name))
            }
            Self::InstrumentUpdated {
                instrument,
                changed,
            } => changed.then(|| format!("Updated instrument \"{}\"", instrument.name)),
            Self::BassCellSet {
                name,
                final_row,
                column,
                value,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set {} cell {column} of bass pattern \"{name}\" to {}",
                    if *final_row { "final" } else { "basic" },
                    bass_value(*value)
                )
            }),
            Self::BassBasicCopied { name, changed, .. } => {
                changed.then(|| format!("Copied basic row to final row of bass pattern \"{name}\""))
            }
            Self::DrumCellSet {
                name,
                final_row,
                column,
                value,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set {} cell {column} of drum pattern \"{name}\" to {}",
                    if *final_row { "final" } else { "basic" },
                    value.map_or_else(|| "hold".to_owned(), |value| format!("key {value:X}"))
                )
            }),
            Self::DrumRowsSet { name, changed, .. } => {
                changed.then(|| format!("Updated rows of drum pattern \"{name}\""))
            }
            Self::RhythmCellSet {
                name,
                column,
                cell,
                changed,
                ..
            } => changed.then(|| {
                let description = match cell {
                    crate::model::rhythm::RhythmCell::Hold => "hold",
                    crate::model::rhythm::RhythmCell::Onset => "onset",
                    crate::model::rhythm::RhythmCell::Rest => "rest",
                };
                format!("Set rhythm cell {column} of \"{name}\" to {description}")
            }),
            Self::ChordBarsSet {
                name,
                bars,
                changed,
                ..
            } => changed.then(|| format!("Set bars of chord progression \"{name}\" to {bars}")),
            Self::ChordEntryAdded { name, index, .. } => Some(format!(
                "Added entry {index} to chord progression \"{name}\""
            )),
            Self::ChordEntryDeleted { name, index, .. } => Some(format!(
                "Deleted entry {index} from chord progression \"{name}\""
            )),
            Self::ChordEntryLocSet {
                name, loc, changed, ..
            } => changed
                .then(|| format!("Moved entry to step {loc} in chord progression \"{name}\"")),
            Self::ChordEntryKindToggled {
                name,
                index,
                to_repeat,
                ..
            } => Some(format!(
                "Set entry {index} of chord progression \"{name}\" to {}",
                if *to_repeat { "repeat" } else { "notes" }
            )),
            Self::ChordEntryRepeatSet {
                name,
                index,
                target,
                changed,
                ..
            } => changed.then(|| {
                format!(
                    "Set repeat target of entry {index} in chord progression \"{name}\" to {target}"
                )
            }),
            Self::ChordEntryRoleSet {
                name,
                index,
                cell,
                changed,
                ..
            } => changed.then(|| {
                format!("Set role of cell {cell} in entry {index} of chord progression \"{name}\"")
            }),
            Self::SongGenerated { .. } => Some("Generated song".to_owned()),
            Self::PatternGenerated { name, .. } => Some(format!("Generated pattern \"{name}\"")),
            Self::PatternRegenerated { name, .. } => {
                Some(format!("Regenerated pattern \"{name}\""))
            }
            Self::PatternRebuilt { name, .. } => Some(format!("Rebuilt pattern \"{name}\"")),
            Self::TransposeCommitted {
                transpose, changed, ..
            } => changed.then(|| format!("Set transpose to {transpose:+}")),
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
            // App-state and read outputs never summarise.
            Self::PlaybackStarted { .. }
            | Self::PlaybackStopped { .. }
            | Self::PlaybackState { .. }
            | Self::SettingsSnapshot { .. }
            | Self::InputOctaveSet { .. }
            | Self::TemplateList(_) => None,
            Self::SongLoopingUpdated {
                looping, changed, ..
            } => changed.then(|| {
                format!(
                    "Turned song looping {}",
                    if *looping { "on" } else { "off" }
                )
            }),
            Self::TemplateSaved { name, .. } => Some(format!("Saved template \"{name}\"")),
            Self::TemplateRenamed {
                previous_name,
                name,
                changed,
                ..
            } => changed.then(|| format!("Renamed template \"{previous_name}\" to \"{name}\"")),
            Self::TemplateDeleted { name } => Some(format!("Deleted template \"{name}\"")),
            Self::TemplateApplied { name } => Some(format!("Applied template \"{name}\"")),
            Self::SongExported { .. } => Some("Exported song to export/music.json".to_owned()),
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
