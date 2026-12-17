//! The JSON encoding of one operation's output (the `result` half of the
//! success envelope).

use serde_json::{Value, json};

use crate::model::note::LaneNote;
use crate::model::step::Meter;
use crate::ui::operations::{FileOutput, OperationOutput};

/// A lane note in the file format's spelling (`null`, `-1`, a pitch, or a
/// `":<hex>"` drum key), matching the model's own serde form.
fn note_json(note: LaneNote) -> Value {
    match note {
        LaneNote::Hold => Value::Null,
        LaneNote::Rest => json!(-1),
        LaneNote::Pitch(pitch) => json!(pitch),
        LaneNote::DrumKey(key) => json!(key.json()),
    }
}

fn meter_json(meter: Option<Meter>) -> Value {
    match meter {
        Some(meter) => json!({ "num": meter.num, "den": meter.den }),
        None => Value::Null,
    }
}

/// Encode one operation output as its `result` JSON value.
pub(super) fn result_json(output: &OperationOutput) -> Value {
    match output {
        OperationOutput::SongList(rows) => json!({
            "songs": rows
                .iter()
                .map(|row| json!({
                    "name": row.name,
                    "title": row.title,
                    "bpm": row.bpm,
                    "bars": row.bars,
                    "patterns": row.patterns,
                    "modified_unix_seconds": row
                        .modified
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                }))
                .collect::<Vec<_>>(),
        }),
        OperationOutput::PatternRenamed {
            pattern_id,
            previous_name,
            name,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PatternDeleted {
            pattern_id,
            name,
            removed_slots,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "removed_slots": removed_slots,
            "summary": output.summary(),
        }),
        OperationOutput::SongMetadataUpdated {
            title,
            author,
            notes,
            changed,
        } => json!({
            "title": title,
            "author": author,
            "notes": notes,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PatternCreated { pattern_id, name } => {
            json!({ "pattern_id": pattern_id, "name": name, "summary": output.summary() })
        }
        OperationOutput::PatternCopied {
            pattern_id,
            source_pattern_id,
            name,
            source_name,
        } => json!({
            "pattern_id": pattern_id,
            "source_pattern_id": source_pattern_id,
            "name": name,
            "source_name": source_name,
            "summary": output.summary(),
        }),
        OperationOutput::PatternMoved {
            pattern_id,
            name,
            from,
            to,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "from": from,
            "to": to,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PatternRegenRowToggled {
            pattern_id,
            name,
            lane,
            row,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "lane": lane.name(),
            "row": row,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PatternLayoutUpdated {
            pattern_id,
            name,
            layout,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "layout": layout,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::ChordSpanSet {
            pattern_id,
            name,
            loc,
            updated,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "loc": loc,
            "updated": updated,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::ChordSpanDeleted {
            pattern_id,
            name,
            loc,
        } => json!({
            "pattern_id": pattern_id, "name": name, "loc": loc, "summary": output.summary(),
        }),
        OperationOutput::ArrangementReferenceInserted {
            pattern_id,
            name,
            slot,
        } => json!({
            "pattern_id": pattern_id, "name": name, "slot": slot, "summary": output.summary(),
        }),
        OperationOutput::ArrangementReferenceReplaced {
            pattern_id,
            name,
            slot,
            previous_pattern_id,
            inserted,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "slot": slot,
            "previous_pattern_id": previous_pattern_id,
            "inserted": inserted,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::ArrangementSlotDuplicated {
            pattern_id,
            name,
            source_slot,
            slot,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "source_slot": source_slot,
            "slot": slot,
            "summary": output.summary(),
        }),
        OperationOutput::ArrangementSlotDuplicatedAsPattern {
            pattern_id,
            name,
            source_pattern_id,
            source_slot,
            slot,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "source_pattern_id": source_pattern_id,
            "source_slot": source_slot,
            "slot": slot,
            "summary": output.summary(),
        }),
        OperationOutput::ArrangementSlotRemoved {
            slot,
            pattern_id,
            name,
        } => json!({
            "slot": slot, "pattern_id": pattern_id, "name": name, "summary": output.summary(),
        }),
        OperationOutput::ArrangementSlotMoved {
            slot,
            to,
            pattern_id,
            name,
            changed,
        } => json!({
            "slot": slot,
            "to": to,
            "pattern_id": pattern_id,
            "name": name,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PlayRangeUpdated {
            play_start,
            play_end,
            changed,
        } => json!({
            "play_start": play_start, "play_end": play_end, "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::SongBpmCycled {
            previous_speed,
            speed,
            bpm,
            previous_bpm,
        } => json!({
            "previous_speed": previous_speed,
            "speed": speed,
            "bpm": bpm,
            "previous_bpm": previous_bpm,
            "summary": output.summary(),
        }),
        OperationOutput::StepLaneNoteSet {
            pattern_id,
            name,
            step,
            lane,
            note,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "step": step,
            "lane": lane.name(),
            "note": note_json(*note),
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::StepLaneCleared {
            pattern_id,
            name,
            step,
            lane,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "step": step,
            "lane": lane.name(),
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::StepTimingCleared {
            pattern_id,
            name,
            step,
            changed,
        } => json!({
            "pattern_id": pattern_id, "name": name, "step": step, "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::StepRangeDeleted {
            pattern_id,
            name,
            start_step,
            end_step,
            lanes,
            include_timing,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "start_step": start_step,
            "end_step": end_step,
            "lanes": lanes.iter().map(|lane| lane.name()).collect::<Vec<_>>(),
            "include_timing": include_timing,
            "summary": output.summary(),
        }),
        OperationOutput::StepRangeTransposed {
            pattern_id,
            name,
            start_step,
            end_step,
            lanes,
            delta,
            changed_count,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "start_step": start_step,
            "end_step": end_step,
            "lanes": lanes.iter().map(|lane| lane.name()).collect::<Vec<_>>(),
            "delta": delta,
            "changed_count": changed_count,
            "summary": output.summary(),
        }),
        OperationOutput::StepTimingUpdated {
            pattern_id,
            name,
            step,
            speed,
            meter,
            step_denominator,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "step": step,
            "speed": speed,
            "meter": meter_json(*meter),
            "step_denominator": step_denominator,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::LaneControlsUpdated {
            pattern_id,
            name,
            step,
            lane,
            tone,
            volume,
            gate,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "step": step,
            "lane": lane.name(),
            "tone": tone,
            "volume": volume,
            "gate": gate,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::File(FileOutput::SongCreated) => {
            json!({ "filename": null, "summary": output.summary() })
        }
        OperationOutput::File(FileOutput::SongOpened { name }) => {
            json!({ "name": name, "filename": name, "summary": output.summary() })
        }
        OperationOutput::File(FileOutput::SongSaved { name }) => {
            json!({ "name": name, "filename": name, "summary": output.summary() })
        }
        OperationOutput::File(FileOutput::SongSavedAs {
            previous_name,
            name,
            carried: _,
        }) => json!({
            "previous_name": previous_name,
            "name": name,
            "filename": name,
            "summary": output.summary(),
        }),
        OperationOutput::File(FileOutput::SongRenamed {
            previous_name,
            name,
            changed,
            was_open,
        }) => json!({
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "was_open": was_open,
            "summary": output.summary(),
        }),
        OperationOutput::File(FileOutput::SongDeleted { name, was_open }) => json!({
            "name": name,
            "was_open": was_open,
            "summary": output.summary(),
        }),
        OperationOutput::OperationsApplied { results } => json!({
            "applied": results.len(),
            "results": results.iter().map(result_json).collect::<Vec<_>>(),
            "summary": output.summary(),
        }),
        // Library/generator outputs encode in `results_library` and
        // playback/settings/template/export outputs in `results_app`.
        other => super::results_library::result_json_library(other)
            .or_else(|| super::results_analysis::result_json_analysis(other))
            .or_else(|| super::results_app::result_json_app(other))
            .unwrap_or(Value::Null),
    }
}
