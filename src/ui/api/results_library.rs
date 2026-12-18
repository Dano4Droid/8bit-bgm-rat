//! The JSON encoding of the library and generator operation outputs
//! (ticket 06), split from [`super::results`] to keep both files
//! within the size ceiling. Returns `None` for every older output.

use serde_json::{Value, json};

use crate::model::chord::{ChordEntry, Role};
use crate::model::chord_symbol::chord_symbol;
use crate::model::library::Library;
use crate::model::melody::CandidateStats;
use crate::ui::operations::OperationOutput;
use crate::ui::operations::song_duration::SongDurationFacts;

fn role_digit(role: Role) -> &'static str {
    match role {
        Role::Unused => "0",
        Role::Required => "1",
        Role::Root => "2",
        Role::Tone => "3",
        Role::Extension => "9",
    }
}

fn cell_value(value: Option<u8>) -> Value {
    value.map_or(Value::Null, |value| json!(value))
}

/// The whole-candidate object regeneration previews and commits carry:
/// the melody keys unchanged, the accompaniment lane counts by the same
/// onset rule, and the melody warnings.
fn candidate_json(candidate: &CandidateStats) -> Value {
    json!({
        "melody_onsets": candidate.melody_onsets,
        "melody_pitches": candidate.melody_pitches,
        "bass_onsets": candidate.bass_onsets,
        "sub_onsets": candidate.sub_onsets,
        "drum_onsets": candidate.drum_onsets,
        "warnings": candidate.warnings,
    })
}

/// Encode the shared duration object both `get_song_duration` and
/// `analyze_song` report.
pub(super) fn duration_json(facts: &SongDurationFacts) -> Value {
    json!({
        "bpm": facts.bpm,
        "speed": facts.speed,
        "meter": { "num": facts.meter.num, "den": facts.meter.den },
        "step": facts.step,
        "seconds_per_bar": facts.seconds_per_bar,
        "play_start": facts.play_start,
        "play_end": facts.play_end,
        "play_range_bars": facts.play_range_bars,
        "estimated_seconds": facts.estimated_seconds,
        "looping": facts.looping,
        "has_timing_overrides": facts.has_timing_overrides,
    })
}

/// The decoded symbol of one progression entry, or `None` when malformed.
///
/// A repeat follows its chain to the eventual mask entry and uses that
/// entry's base; the loop bound is the entry count, so an in-memory cyclic
/// chain terminates as `None` instead of spinning.
fn chord_entry_symbol(entries: &[ChordEntry], index: usize) -> Option<String> {
    let mut current = index;
    for _ in 0..entries.len() {
        let entry = entries.get(current)?;
        if let Some(mask) = entry.notes {
            return Some(chord_symbol(mask, entry.base));
        }
        current = entry.repeat?;
    }
    None
}

/// Serialize the library in its file spelling, then add the API-only entry
/// `symbol` fields. The derived field never reaches the model or song files.
fn library_json(library: &Library) -> Option<Value> {
    let mut value = serde_json::to_value(library).ok()?;
    let chords = value.get_mut("chords")?.as_array_mut()?;
    for (chord, chord_json) in library.chords.iter().zip(chords) {
        let entries = chord_json.get_mut("entries")?.as_array_mut()?;
        for (index, entry_json) in entries.iter_mut().enumerate() {
            let symbol =
                chord_entry_symbol(&chord.entries, index).map_or(Value::Null, Value::String);
            entry_json
                .as_object_mut()?
                .insert("symbol".to_owned(), symbol);
        }
    }
    Some(value)
}

/// Encode one library/generator output as its `result` JSON value.
pub(super) fn result_json_library(output: &OperationOutput) -> Option<Value> {
    let value = match output {
        OperationOutput::LibrarySnapshot(library) => json!({
            "library": library_json(library)?,
        }),
        OperationOutput::SongGeneratorSnapshot { generator, bpm } => json!({
            "generator": serde_json::to_value(generator).ok()?,
            "bpm": bpm,
        }),
        OperationOutput::SongDuration(facts) => duration_json(facts),
        OperationOutput::LibraryItemAdded {
            kind,
            id,
            name,
            index,
        } => json!({
            "kind": kind.name(), "id": id, "name": name, "index": index,
            "summary": output.summary(),
        }),
        OperationOutput::LibraryItemCopied {
            kind,
            id,
            source_id,
            name,
            source_name,
            index,
        } => json!({
            "kind": kind.name(), "id": id, "source_id": source_id,
            "name": name, "source_name": source_name, "index": index,
            "summary": output.summary(),
        }),
        OperationOutput::LibraryItemDeleted {
            kind,
            id,
            name,
            index,
        } => json!({
            "kind": kind.name(), "id": id, "name": name, "index": index,
            "summary": output.summary(),
        }),
        OperationOutput::LibraryItemMoved {
            kind,
            id,
            name,
            from,
            to,
            changed,
        } => json!({
            "kind": kind.name(), "id": id, "name": name, "from": from, "to": to,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::LibraryItemRenamed {
            kind,
            id,
            previous_name,
            name,
            changed,
        } => json!({
            "kind": kind.name(), "id": id, "previous_name": previous_name,
            "name": name, "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::LibraryReset => json!({ "summary": output.summary() }),
        OperationOutput::PresetUpdated { preset, changed } => json!({
            "preset": serde_json::to_value(preset).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::GeneratorUpdated { generator, changed } => json!({
            "generator": serde_json::to_value(generator).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::ToneUpdated { tone, changed } => json!({
            "tone": serde_json::to_value(tone).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::InstrumentUpdated {
            instrument,
            changed,
        } => json!({
            "instrument": serde_json::to_value(instrument).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::BassCellSet {
            id,
            name,
            final_row,
            column,
            value,
            changed,
        } => json!({
            "id": id, "name": name, "final_row": final_row, "column": column,
            "value": cell_value(*value), "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::BassBasicCopied { id, name, changed } => json!({
            "id": id, "name": name, "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::DrumCellSet {
            id,
            name,
            final_row,
            column,
            value,
            changed,
        } => json!({
            "id": id, "name": name, "final_row": final_row, "column": column,
            "value": cell_value(*value), "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::DrumRowsSet {
            id,
            name,
            basic,
            final_row,
            changed,
        } => json!({
            "id": id, "name": name,
            "basic": serde_json::to_value(basic).ok()?,
            "final": serde_json::to_value(final_row).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::RhythmCellSet {
            id,
            name,
            column,
            cell,
            changed,
        } => json!({
            "id": id, "name": name, "column": column,
            "cell": serde_json::to_value(cell).ok()?,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::ChordBarsSet {
            id,
            name,
            bars,
            changed,
        } => json!({
            "id": id, "name": name, "bars": bars, "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::ChordEntryAdded { id, name, index } => json!({
            "id": id, "name": name, "index": index, "summary": output.summary(),
        }),
        OperationOutput::ChordEntryDeleted { id, name, index } => json!({
            "id": id, "name": name, "index": index, "summary": output.summary(),
        }),
        OperationOutput::ChordEntryLocSet {
            id,
            name,
            index,
            loc,
            changed,
        } => json!({
            "id": id, "name": name, "index": index, "loc": loc,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::ChordEntryKindToggled {
            id,
            name,
            index,
            to_repeat,
        } => json!({
            "id": id, "name": name, "index": index, "to_repeat": to_repeat,
            "summary": output.summary(),
        }),
        OperationOutput::ChordEntryRepeatSet {
            id,
            name,
            index,
            target,
            changed,
        } => json!({
            "id": id, "name": name, "index": index, "target": target,
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::ChordEntryRoleSet {
            id,
            name,
            index,
            cell,
            role,
            changed,
        } => json!({
            "id": id, "name": name, "index": index, "cell": cell,
            "role": role_digit(*role), "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::ChordEntryMaskSet { changed, .. } => json!({
            "changed": changed, "summary": output.summary(),
        }),
        OperationOutput::SongGenerated {
            patterns,
            bars,
            warnings,
        } => json!({
            "patterns": patterns, "bars": bars, "warnings": warnings,
            "summary": output.summary(),
        }),
        OperationOutput::PatternGenerated {
            pattern_id,
            name,
            pool_index,
            arrangement_slot,
        } => json!({
            "pattern_id": pattern_id, "name": name, "pool_index": pool_index,
            "arrangement_slot": arrangement_slot, "summary": output.summary(),
        }),
        OperationOutput::PatternRegenerated {
            pattern_id,
            name,
            seed,
            keep_seed,
            candidate,
        } => json!({
            "pattern_id": pattern_id, "name": name, "seed": seed,
            "keep_seed": keep_seed, "warnings": candidate.warnings,
            "candidate": candidate_json(candidate), "summary": output.summary(),
        }),
        OperationOutput::PatternRegenerationPreviewed {
            pattern_id,
            name,
            seed,
            candidate,
        } => json!({
            "pattern_id": pattern_id, "name": name, "seed": seed,
            "dry_run": true, "changed": false,
            "candidate": candidate_json(candidate),
        }),
        OperationOutput::ArrangementSlotRegenerated {
            slot,
            pattern_id,
            source_pattern_id,
            cloned,
            name,
            seed,
            keep_seed,
            candidate,
        } => json!({
            "slot": slot, "pattern_id": pattern_id,
            "source_pattern_id": source_pattern_id, "cloned": cloned,
            "name": name, "seed": seed, "keep_seed": keep_seed,
            "warnings": candidate.warnings, "candidate": candidate_json(candidate),
            "summary": output.summary(),
        }),
        OperationOutput::ArrangementSlotRegenerationPreviewed {
            slot,
            source_pattern_id,
            seed,
            candidate,
        } => json!({
            "slot": slot, "source_pattern_id": source_pattern_id,
            "seed": seed, "dry_run": true, "changed": false,
            "candidate": candidate_json(candidate),
        }),
        OperationOutput::PatternRebuilt { pattern_id, name } => json!({
            "pattern_id": pattern_id, "name": name, "summary": output.summary(),
        }),
        OperationOutput::TransposeCommitted {
            transpose,
            pattern_id,
            shifted_patterns,
            changed,
        } => json!({
            "transpose": transpose, "pattern_id": pattern_id,
            "shifted_patterns": shifted_patterns, "changed": changed,
            "summary": output.summary(),
        }),
        _ => return None,
    };
    Some(value)
}
