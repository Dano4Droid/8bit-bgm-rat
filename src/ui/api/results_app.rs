//! The JSON encoding of the playback, settings, template and export
//! operation outputs (ticket 07), split from [`super::results`] to keep
//! both files within the size ceiling. Returns `None` for every older
//! output. Reads carry no `summary` key; mutations carry one (app-state
//! operations always `null`, proving their exclusion).

use serde_json::{Value, json};

use crate::ui::operations::OperationOutput;
use crate::ui::playback::PlaybackKind;

fn kind_name(kind: PlaybackKind) -> &'static str {
    match kind {
        PlaybackKind::Stopped => "stopped",
        PlaybackKind::Song => "song",
        PlaybackKind::Tracker => "tracker",
        PlaybackKind::Preview => "preview",
    }
}

/// Encode one app-family output as its `result` JSON value.
pub(super) fn result_json_app(output: &OperationOutput) -> Option<Value> {
    let value = match output {
        OperationOutput::PlaybackStarted { kind } => json!({
            "kind": kind_name(*kind),
            "summary": output.summary(),
        }),
        OperationOutput::PlaybackStopped { previous } => json!({
            "kind": "stopped",
            "previous": kind_name(*previous),
            "summary": output.summary(),
        }),
        OperationOutput::PlaybackState { kind, looping } => json!({
            "kind": kind_name(*kind),
            "looping": looping,
        }),
        OperationOutput::SongLoopingUpdated { looping, changed } => json!({
            "looping": looping,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::SettingsSnapshot { input_octave } => json!({
            "input_octave": input_octave,
        }),
        OperationOutput::InputOctaveSet {
            input_octave,
            changed,
        } => json!({
            "input_octave": input_octave,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::TemplateList(rows) => json!({
            "templates": rows
                .iter()
                .map(|row| json!({
                    "name": row.name,
                    "counts": row.counts,
                    "modified_unix_seconds": row
                        .modified
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                }))
                .collect::<Vec<_>>(),
        }),
        OperationOutput::TemplateSaved { name, overwritten } => json!({
            "name": name,
            "overwritten": overwritten,
            "summary": output.summary(),
        }),
        OperationOutput::TemplateRenamed {
            previous_name,
            name,
            changed,
        } => json!({
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::TemplateDeleted { name } => json!({
            "name": name,
            "summary": output.summary(),
        }),
        OperationOutput::TemplateApplied { name } => json!({
            "name": name,
            "summary": output.summary(),
        }),
        OperationOutput::SongExported { bars, patterns } => json!({
            "path": "export/music.json",
            "bars": bars,
            "patterns": patterns,
            "summary": output.summary(),
        }),
        _ => return None,
    };
    Some(value)
}
