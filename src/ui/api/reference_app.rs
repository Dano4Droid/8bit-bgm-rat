//! The playback, settings, template and export section of the generated
//! operation reference (ticket 07), split from [`super::reference`] to
//! keep both files within the size ceiling. `operation_names` and the
//! reference builder chain this table after the older ones.

use super::reference::OperationSpec;

/// Every playback/settings/template/export operation the API dispatches.
pub const APP_OPERATIONS: &[OperationSpec] = &[
    OperationSpec {
        name: "start_song_playback",
        description: "Start (or restart) song playback from the play range. \
            App-state: no undo snapshot, does not mark the song dirty, no \
            summary. With no open song it answers validation_failed \
            (\"open a song to play\"); with an empty arrangement, \
            \"the arrangement has no slots\".",
        request_example: "{}",
        response_example: r#"{"kind": "song", "summary": null}"#,
    },
    OperationSpec {
        name: "start_tracker_playback",
        description: "Start (or restart) the tracker's one-pattern loop at \
            its cursor row. App-state: no undo, no dirty, no summary. \
            With no tracker open it answers validation_failed.",
        request_example: "{}",
        response_example: r#"{"kind": "tracker", "summary": null}"#,
    },
    OperationSpec {
        name: "stop_playback",
        description: "Stop whatever transport is running (song, tracker or \
            preview). App-state: no undo, no dirty, no summary; stopping \
            when already stopped still succeeds (previous: \"stopped\").",
        request_example: "{}",
        response_example: r#"{"kind": "stopped", "previous": "song", "summary": null}"#,
    },
    OperationSpec {
        name: "get_playback",
        description: "Read the transport kind (stopped|song|tracker|preview) \
            and the open song's stored looping flag (null with no song \
            open). Read-only: no summary.",
        request_example: "{}",
        response_example: r#"{"kind": "stopped", "looping": true}"#,
    },
    OperationSpec {
        name: "set_song_looping",
        description: "Set the song's loop flag (\"looping\" is required). \
            Document carve-out: marks dirty with no undo snapshot and is \
            picked up live by a running song transport; setting the \
            current value is a no-op (changed: false, no summary).",
        request_example: r#"{"looping": false}"#,
        response_example: r#"{"looping": false, "changed": true, "summary": "Turned song looping off"}"#,
    },
    OperationSpec {
        name: "get_settings",
        description: "Read the app settings: the persisted input octave \
            (0..=4). Read-only: no summary.",
        request_example: "{}",
        response_example: r#"{"input_octave": 2}"#,
    },
    OperationSpec {
        name: "get_song",
        description: "Read the open song's whole document (metadata, generator, \
            patterns with ids/names/layout/chord spans/steps, arrangement slot \
            ids, playback/loop/play-range, libraries) in the song file's own \
            JSON spelling, plus its saved filename (null when untitled) and \
            dirty flag. Every document.patterns[].chord is additive and \
            API-only: decoded from the pattern's lowest-loc chord span using \
            the span's notes and optional base, same rule and field name as \
            analyze_song.patterns[].chord; null only when the pattern has no \
            chord spans (the decoder is total for stored masks). It is computed \
            at encoding time only and never stored in the song file; all other \
            document fields and embedded libraries are unchanged. Read-only: \
            no summary, no state change.",
        request_example: "{}",
        response_example: r#"{"filename": "anthem", "dirty": true, "document": {"format": "8bit-bgm-rat-song", "version": 1, "libraries": {"presets": [], "chords": [], "bass": [], "drums": [], "rhythms": [], "tones": [], "instruments": []}, "metadata": {"title": "Anthem", "author": "Rat", "notes": ""}, "generator": {"preset": 0, "seed": 123456789, "bars": 8, "share_identical": true, "speed": 216, "meter": {"num": 4, "den": 4}, "step": 16, "chord": 0, "bass": 4, "bass_quantize": 14, "bass_final_bar": 8, "drums": 4, "drums_final_bar": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 2, "melo_use16": true, "transpose": 0, "layout": {"sub": true, "drums": true, "reverb": false}}, "patterns": [{"id": 1, "name": "Lead", "chord": null, "chord_spans": [], "steps": []}], "arrangement": [1], "playback": {"loop": true, "play_start": 0, "play_end": 0}}}"#,
    },
    OperationSpec {
        name: "set_input_octave",
        description: "Set and persist the input octave (0..=4; out of range \
            answers validation_failed). App-state: no undo, no dirty, no \
            summary. Refused (forbidden) inside a tracker range \
            selection. Setting the current value is a no-op.",
        request_example: r#"{"input_octave": 4}"#,
        response_example: r#"{"input_octave": 4, "changed": true, "summary": null}"#,
    },
    OperationSpec {
        name: "list_templates",
        description: "List every template file with its library counts \
            (presets/chords/bass/drums/rhythms/tones/instruments, or \"-\" \
            for an unreadable template) and modified time. Read-only.",
        request_example: "{}",
        response_example: r#"{"templates": [{"name": "Kit", "counts": "1/4/5/5/4/12/15", "modified_unix_seconds": 1790000000}]}"#,
    },
    OperationSpec {
        name: "create_template",
        description: "Create a template holding the built-in library \
            snapshot. Onto an existing name the call needs \"overwrite\": \
            true, otherwise confirmation_needed and nothing changes; the \
            write is atomic. Bad names answer validation_failed.",
        request_example: r#"{"name": "Kit"}"#,
        response_example: r#"{"name": "Kit", "overwritten": false, "summary": "Saved template \"Kit\""}"#,
    },
    OperationSpec {
        name: "rename_template",
        description: "Rename the template file \"name\" to \"new_name\". \
            Onto an existing target the call needs \"overwrite\": true, \
            otherwise confirmation_needed. Renaming to the same name is a \
            no-op (changed: false, no summary); a missing source answers \
            not_found. The open song is untouched.",
        request_example: r#"{"name": "Kit", "new_name": "Kit2"}"#,
        response_example: r#"{"previous_name": "Kit", "name": "Kit2", "changed": true, "summary": "Renamed template \"Kit\" to \"Kit2\""}"#,
    },
    OperationSpec {
        name: "delete_template",
        description: "Delete the named template file. Always needs \
            \"confirm\": true, otherwise confirmation_needed and nothing \
            changes; a missing file answers not_found.",
        request_example: r#"{"name": "Kit", "confirm": true}"#,
        response_example: r#"{"name": "Kit", "summary": "Deleted template \"Kit\""}"#,
    },
    OperationSpec {
        name: "save_template_from_song",
        description: "Write the open song's current library over template \
            \"name\" (atomic, validated). Onto an existing target the \
            call needs \"overwrite\": true, otherwise \
            confirmation_needed. With no song open it answers not_found.",
        request_example: r#"{"name": "Kit", "overwrite": true}"#,
        response_example: r#"{"name": "Kit", "overwritten": true, "summary": "Saved template \"Kit\""}"#,
    },
    OperationSpec {
        name: "apply_template",
        description: "Apply template \"name\"'s library to the open song \
            after validating every reference. One undo snapshot and \
            dirty, exactly like the Configs page. A missing template \
            answers not_found; broken references answer \
            validation_failed naming them; a progression change over a \
            non-empty pool answers forbidden.",
        request_example: r#"{"name": "Kit"}"#,
        response_example: r#"{"name": "Kit", "summary": "Applied template \"Kit\""}"#,
    },
    OperationSpec {
        name: "export_song",
        description: "Compile the open song and atomically write \
            export/music.json (pretty JSON, 4 channels). File-output: \
            no undo snapshot, does not mark dirty, summarises on success. \
            An empty arrangement/pool or a compile failure answers \
            validation_failed naming the cause and leaves any previous \
            export byte-identical.",
        request_example: "{}",
        response_example: r#"{"path": "export/music.json", "bars": 8, "patterns": 4, "summary": "Exported song to export/music.json"}"#,
    },
    OperationSpec {
        name: "undo",
        description: "Undo the last snapshot-producing operation, restoring \
            the whole song exactly as it was (\"{}\" payload; fields are \
            ignored). The restore always marks the song dirty and records \
            no chat-history summary. On an empty undo stack it answers \
            validation_failed (\"nothing to undo\"); while playback is \
            running it answers validation_failed naming playback. Both \
            refusals change nothing. A new mutation after an undo clears \
            the redo stack. Snapshots carry no labels, so the summary \
            stays generic.",
        request_example: "{}",
        response_example: r#"{"changed": true, "summary": "Undid last operation"}"#,
    },
    OperationSpec {
        name: "redo",
        description: "Reapply the last undone operation (\"{}\" payload; \
            fields are ignored). The restore always marks the song dirty \
            and records no chat-history summary. On an empty redo stack \
            it answers validation_failed (\"nothing to redo\"); while \
            playback is running it answers validation_failed naming \
            playback. Both refusals change nothing. A new \
            snapshot-producing mutation after an undo clears the redo \
            stack.",
        request_example: "{}",
        response_example: r#"{"changed": true, "summary": "Redid operation"}"#,
    },
];
