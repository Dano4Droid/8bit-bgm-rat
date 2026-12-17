//! The JSON encoding of the `analyze_song` result: the four top-level
//! sections, with the duration object borrowed from the shared encoder.

use serde_json::{Value, json};

use crate::ui::operations::OperationOutput;

use super::results_library::duration_json;

/// Encode an analysis output as its `result` JSON value.
pub(super) fn result_json_analysis(output: &OperationOutput) -> Option<Value> {
    let OperationOutput::SongAnalyzed(analysis) = output else {
        return None;
    };
    Some(json!({
        "duration": analysis
            .duration
            .as_ref()
            .map(duration_json)
            .unwrap_or(Value::Null),
        "patterns": analysis
            .patterns
            .iter()
            .map(|pattern| json!({
                "id": pattern.id,
                "name": pattern.name,
                "chord": pattern.chord,
                "melody_onsets": pattern.melody_onsets,
                "melody_pitches": pattern.melody_pitches,
                "warnings": pattern.warnings,
            }))
            .collect::<Vec<_>>(),
        "arrangement": analysis
            .arrangement
            .iter()
            .map(|slot| json!({
                "slot": slot.slot,
                "pattern_id": slot.pattern_id,
                "name": slot.name,
                "drum_fill": slot.drum_fill,
            }))
            .collect::<Vec<_>>(),
        "loop_seam": analysis.loop_seam.as_ref().map_or(Value::Null, |seam| json!({
            "from_slot": seam.from_slot,
            "to_slot": seam.to_slot,
            "warning": seam.warning,
        })),
    }))
}
