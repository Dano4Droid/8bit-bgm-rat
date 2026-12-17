//! The JSON encoding of the playback, settings, template and export
//! operation outputs (ticket 07), split from [`super::results`] to keep
//! both files within the size ceiling. Returns `None` for every older
//! output. Reads carry no `summary` key; mutations carry one (app-state
//! operations always `null`, proving their exclusion).

use serde_json::{Value, json};

use crate::model::chord_symbol::chord_symbol;
use crate::model::song::Song;
use crate::ui::operations::{AppOutput, OperationOutput};
use crate::ui::playback::PlaybackKind;

fn kind_name(kind: PlaybackKind) -> &'static str {
    match kind {
        PlaybackKind::Stopped => "stopped",
        PlaybackKind::Song => "song",
        PlaybackKind::Tracker => "tracker",
        PlaybackKind::Preview => "preview",
    }
}

/// Serialize the song in its file spelling, then add the API-only pattern
/// `chord` fields decoded from each pattern's lowest-loc chord span. The
/// derived field never reaches the model or song files.
fn song_document_json(document: &Song) -> Option<Value> {
    let mut value = serde_json::to_value(document).ok()?;
    let patterns = value.get_mut("patterns")?.as_array_mut()?;
    for (pattern, pattern_json) in document.patterns.iter().zip(patterns) {
        let chord = pattern
            .chord_spans
            .iter()
            .min_by_key(|span| span.loc)
            .map(|span| chord_symbol(span.notes, span.base))
            .map_or(Value::Null, Value::String);
        pattern_json
            .as_object_mut()?
            .insert("chord".to_owned(), chord);
    }
    Some(value)
}

/// Encode one app-family output as its `result` JSON value.
pub(super) fn result_json_app(output: &OperationOutput) -> Option<Value> {
    let OperationOutput::App(inner) = output else {
        return None;
    };
    let value = match inner {
        AppOutput::PlaybackStarted { kind } => json!({
            "kind": kind_name(*kind),
            "summary": output.summary(),
        }),
        AppOutput::PlaybackStopped { previous } => json!({
            "kind": "stopped",
            "previous": kind_name(*previous),
            "summary": output.summary(),
        }),
        AppOutput::PlaybackState { kind, looping } => json!({
            "kind": kind_name(*kind),
            "looping": looping,
        }),
        AppOutput::SongLoopingUpdated { looping, changed } => json!({
            "looping": looping,
            "changed": changed,
            "summary": output.summary(),
        }),
        AppOutput::SettingsSnapshot { input_octave } => json!({
            "input_octave": input_octave,
        }),
        AppOutput::SongDocument {
            filename,
            dirty,
            document,
        } => json!({
            "filename": filename,
            "dirty": dirty,
            "document": song_document_json(document)?,
        }),
        AppOutput::InputOctaveSet {
            input_octave,
            changed,
        } => json!({
            "input_octave": input_octave,
            "changed": changed,
            "summary": output.summary(),
        }),
        AppOutput::TemplateList(rows) => json!({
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
        AppOutput::TemplateSaved { name, overwritten } => json!({
            "name": name,
            "overwritten": overwritten,
            "summary": output.summary(),
        }),
        AppOutput::TemplateRenamed {
            previous_name,
            name,
            changed,
        } => json!({
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "summary": output.summary(),
        }),
        AppOutput::TemplateDeleted { name } => json!({
            "name": name,
            "summary": output.summary(),
        }),
        AppOutput::TemplateApplied { name } => json!({
            "name": name,
            "summary": output.summary(),
        }),
        AppOutput::SongExported { bars, patterns } => json!({
            "path": "export/music.json",
            "bars": bars,
            "patterns": patterns,
            "summary": output.summary(),
        }),
        // Encoder literals, deliberately not `output.summary()`: the
        // operation summary stays `None` so API undo/redo record no
        // chat-history entry, while the wire result still names what
        // happened. Snapshots carry no labels, so these stay generic.
        AppOutput::UndoPerformed => json!({
            "changed": true,
            "summary": "Undid last operation",
        }),
        AppOutput::RedoPerformed => json!({
            "changed": true,
            "summary": "Redid operation",
        }),
    };
    Some(value)
}
