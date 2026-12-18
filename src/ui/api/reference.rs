//! The generated operation reference: the authoritative, embeddable text a
//! chat run's system addendum carries (ticket 11). It is a pure function of
//! the implemented-operation table below — later tickets extend the table as
//! they migrate families, and the tests pin the table to dispatch.

/// One implemented operation in the reference table.
pub struct OperationSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub request_example: &'static str,
    pub response_example: &'static str,
}

/// Every operation the API dispatches today. This table and `dispatch`
/// must agree; `tests::reference` cross-checks both directions.
pub const OPERATIONS: &[OperationSpec] = &[
    OperationSpec {
        name: "list_songs",
        description: "List every song file in the workspace with its table metadata \
            (name, title, bpm, bars, patterns, modified_unix_seconds). Read-only.",
        request_example: "{}",
        response_example: r#"{"songs": [{"name": "anthem", "title": "Anthem", "bpm": 140, "bars": 16, "patterns": 4, "modified_unix_seconds": 1790000000}]}"#,
    },
    OperationSpec {
        name: "rename_pattern",
        description: "Rename one pool pattern by id. Takes one undo snapshot and marks \
            the song dirty, exactly like the Song page prompt; renaming to the current \
            name is a no-op (changed: false, no snapshot, no summary).",
        request_example: r#"{"pattern_id": 1, "name": "Lead"}"#,
        response_example: r#"{"pattern_id": 1, "previous_name": "Pattern 1", "name": "Lead", "changed": true, "summary": "Renamed pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "new_song",
        description: "Replace the open song with a fresh untitled song. Over a \
            dirty song the call needs \"discard\": true, otherwise it answers \
            confirmation_needed and changes nothing. The new song has no \
            saved-file binding (filename: null).",
        request_example: r#"{"discard": true}"#,
        response_example: r#"{"filename": null, "summary": "Created a new song"}"#,
    },
    OperationSpec {
        name: "open_song",
        description: "Open the named song file as the live document and bind \
            to it. Over a dirty song the call needs \"discard\": true, \
            otherwise confirmation_needed; a missing file answers not_found \
            and a corrupt one io_error, leaving the open document untouched. \
            Names with separators or traversal answer validation_failed.",
        request_example: r#"{"name": "anthem", "discard": true}"#,
        response_example: r#"{"name": "anthem", "filename": "anthem", "summary": "Opened song \"anthem\""}"#,
    },
    OperationSpec {
        name: "save_song",
        description: "Save the open song to its bound filename with the same \
            atomic write as the UI Save, clearing the dirty flag. An \
            untitled song answers validation_failed: give it a name with \
            save_song_as first.",
        request_example: "{}",
        response_example: r#"{"name": "anthem", "filename": "anthem", "summary": "Saved song \"anthem\""}"#,
    },
    OperationSpec {
        name: "save_song_as",
        description: "Save the open song under a new name and bind to it. \
            Onto an existing file other than the bound name the call needs \
            \"overwrite\": true, otherwise confirmation_needed and nothing \
            changes; the write is atomic (temp file plus rename).",
        request_example: r#"{"name": "anthem2", "overwrite": true}"#,
        response_example: r#"{"previous_name": "anthem", "name": "anthem2", "filename": "anthem2", "summary": "Saved song as \"anthem2\""}"#,
    },
    OperationSpec {
        name: "rename_song",
        description: "Rename the song file \"name\" to \"new_name\". Renaming \
            the open song moves its binding; the document and dirty flag are \
            untouched. Onto an existing target the call needs \
            \"overwrite\": true, otherwise confirmation_needed. Renaming to \
            the same name is a no-op (changed: false, no summary).",
        request_example: r#"{"name": "anthem", "new_name": "anthem2"}"#,
        response_example: r#"{"previous_name": "anthem", "name": "anthem2", "changed": true, "was_open": true, "summary": "Renamed song \"anthem\" to \"anthem2\""}"#,
    },
    OperationSpec {
        name: "delete_song",
        description: "Delete the named song file. Always needs \
            \"confirm\": true, otherwise confirmation_needed and nothing \
            changes. Deleting the open song clears its binding and leaves \
            the document open untitled and unsaved (was_open: true).",
        request_example: r#"{"name": "anthem", "confirm": true}"#,
        response_example: r#"{"name": "anthem", "was_open": false, "summary": "Deleted song \"anthem\""}"#,
    },
    OperationSpec {
        name: "delete_pattern",
        description: "Delete one pool pattern and its arrangement slots. When the \
            pattern is still referenced by the arrangement the call needs \
            \"confirm\": true, otherwise it answers confirmation_needed and \
            changes nothing.",
        request_example: r#"{"pattern_id": 1, "confirm": true}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "removed_slots": 2, "summary": "Deleted pattern \"Lead\" (2 arrangement slot(s))"}"#,
    },
    OperationSpec {
        name: "set_song_metadata",
        description: "Set free-form song metadata (title/author/notes); an absent \
            or null field leaves it unchanged, \"\" clears it. One undo snapshot \
            and dirty when anything changes; an unchanged update is a no-op \
            (changed: false, no summary).",
        request_example: r#"{"title": "Anthem", "author": "Rat"}"#,
        response_example: r#"{"title": "Anthem", "author": "Rat", "notes": "", "changed": true, "summary": "Updated song metadata"}"#,
    },
    OperationSpec {
        name: "new_pattern",
        description: "Append a new empty pattern to the pool. Without \"name\" it \
            gets the Song page default `Pattern {n+1}`; a bad name answers \
            validation_failed. One undo snapshot and dirty.",
        request_example: r#"{"name": "Lead"}"#,
        response_example: r#"{"pattern_id": 2, "name": "Lead", "summary": "Created pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "copy_pattern",
        description: "Clone one pool pattern under a new id with \"*\" appended to \
            its name. One undo snapshot and dirty; a missing pattern answers \
            not_found.",
        request_example: r#"{"pattern_id": 1}"#,
        response_example: r#"{"pattern_id": 2, "source_pattern_id": 1, "name": "Lead*", "source_name": "Lead", "summary": "Copied pattern \"Lead\" to \"Lead*\""}"#,
    },
    OperationSpec {
        name: "move_pattern",
        description: "Move one pool pattern to to_index in pool order. Same-index \
            is a no-op (changed: false, no snapshot, no summary); an index past \
            the pool end answers validation_failed.",
        request_example: r#"{"pattern_id": 1, "to_index": 2}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "from": 0, "to": 2, "changed": true, "summary": "Moved pattern \"Lead\" from 0 to 2"}"#,
    },
    OperationSpec {
        name: "toggle_regen_row",
        description: "Flip a generated pattern's stored bass or drums regen row \
            (lane: \"bass\" or \"drums\"); the next regenerate applies it. A \
            hand-made pattern (no origin) is a no-op: row null, changed false.",
        request_example: r#"{"pattern_id": 1, "lane": "bass"}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "lane": "bass", "row": "final", "changed": true, "summary": "Set bass regen row of pattern \"Lead\" to final"}"#,
    },
    OperationSpec {
        name: "set_pattern_layout",
        description: "Set a pattern's layout override ({\"sub\",\"drums\",\"reverb\"} \
            booleans; only the six legal combinations) or clear it with null. \
            One undo snapshot and dirty when it changes.",
        request_example: r#"{"pattern_id": 1, "layout": {"sub": true, "drums": true, "reverb": false}}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "layout": {"sub": true, "drums": true, "reverb": false}, "changed": true, "summary": "Set layout of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "set_chord_span",
        description: "Write the chord span at loc (0..15): a 12-cell notes mask \
            string plus optional base (null or a cell the base fits). An empty \
            pattern grows only its step-0 span. One undo snapshot and dirty \
            when the stored span changes.",
        request_example: r#"{"pattern_id": 1, "loc": 8, "notes": "209019030909", "base": null}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "loc": 8, "updated": false, "changed": true, "summary": "Set chord span at step 8 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "delete_chord_span",
        description: "Delete the chord span at loc. The step-0 span is refused \
            (validation_failed) while other spans remain; deleting the sole \
            span restores the empty state. A missing loc answers not_found.",
        request_example: r#"{"pattern_id": 1, "loc": 8}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "loc": 8, "summary": "Deleted chord span at step 8 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "insert_arrangement_reference",
        description: "Insert a pool pattern reference at arrangement slot (slot \
            may equal the length to append). The first insert stores play \
            range 0-0. One undo snapshot and dirty.",
        request_example: r#"{"pattern_id": 1, "slot": 0}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "slot": 0, "summary": "Inserted pattern \"Lead\" at arrangement slot 0"}"#,
    },
    OperationSpec {
        name: "replace_arrangement_reference",
        description: "Replace the reference at arrangement slot with a pool \
            pattern; an empty arrangement inserts at slot 0 (inserted: true). \
            Replacing with the same pattern is a no-op (changed: false).",
        request_example: r#"{"pattern_id": 1, "slot": 0}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "slot": 0, "previous_pattern_id": 2, "inserted": false, "changed": true, "summary": "Replaced arrangement slot 0 (was pattern 2) with \"Lead\""}"#,
    },
    OperationSpec {
        name: "duplicate_arrangement_slot",
        description: "Duplicate the reference at slot directly after it. One \
            undo snapshot and dirty; a missing slot answers validation_failed.",
        request_example: r#"{"slot": 0}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "source_slot": 0, "slot": 1, "summary": "Duplicated arrangement slot 0 (pattern \"Lead\")"}"#,
    },
    OperationSpec {
        name: "duplicate_arrangement_slot_as_pattern",
        description: "Clone the pattern at slot as a new pool pattern (name + \
            \"*\") and reference it directly after the slot. One undo snapshot \
            and dirty.",
        request_example: r#"{"slot": 0}"#,
        response_example: r#"{"pattern_id": 2, "name": "Lead*", "source_pattern_id": 1, "source_slot": 0, "slot": 1, "summary": "Duplicated arrangement slot 0 as pattern \"Lead*\""}"#,
    },
    OperationSpec {
        name: "remove_arrangement_slot",
        description: "Remove the arrangement slot at slot; the play range clamps \
            into what remains. One undo snapshot and dirty.",
        request_example: r#"{"slot": 1}"#,
        response_example: r#"{"slot": 1, "pattern_id": 1, "name": "Lead", "summary": "Removed arrangement slot 1 (pattern \"Lead\")"}"#,
    },
    OperationSpec {
        name: "move_arrangement_slot",
        description: "Swap the arrangement slots at slot and to (the manual move \
            swaps). Same-slot is a no-op (changed: false, no summary).",
        request_example: r#"{"slot": 0, "to": 2}"#,
        response_example: r#"{"slot": 0, "to": 2, "pattern_id": 1, "name": "Lead", "changed": true, "summary": "Moved arrangement slot 0 to 2 (pattern \"Lead\")"}"#,
    },
    OperationSpec {
        name: "set_play_range",
        description: "Set either play-range handle (play_start/play_end), clamped \
            into the arrangement. A changed range takes the \"Set play range \
            a-b\" summary, marks dirty, clears the export summary and stops \
            song playback; an unchanged range answers changed: false with no \
            summary — a no-op leaves the song clean, with the dirty flag, \
            status line and export summary untouched. Neither case takes an \
            undo snapshot.",
        request_example: r#"{"play_start": 1, "play_end": 3}"#,
        response_example: r#"{"play_start": 1, "play_end": 3, "changed": true, "summary": "Set play range 1-3"}"#,
    },
    OperationSpec {
        name: "reset_play_range",
        description: "Reset the play range to the whole arrangement (0-0 when \
            empty). A changed range takes the \"Set play range a-b\" summary, \
            marks dirty, clears the export summary and stops song playback; \
            an already-full range answers changed: false with no summary — a \
            no-op leaves the song clean, with the dirty flag, status line and \
            export summary untouched. Neither case takes an undo snapshot.",
        request_example: "{}",
        response_example: r#"{"play_start": 0, "play_end": 3, "changed": true, "summary": "Set play range 0-3"}"#,
    },
    OperationSpec {
        name: "set_step_lane_note",
        description: "Write one lane cell's note in the file spelling: null hold, \
            -1 rest, 0..59 pitch, or \":<hex>\" drum key (1..=15 to a mapped \
            instrument). Tone/volume/gate controls are preserved, exactly like \
            tracker grid entry. One undo snapshot only when the note changes.",
        request_example: r#"{"pattern_id": 1, "step": 0, "lane": "melody", "note": 36}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "step": 0, "lane": "melody", "note": 36, "changed": true, "summary": "Set melody step 0 of pattern \"Lead\" to pitch 36"}"#,
    },
    OperationSpec {
        name: "clear_step_lane",
        description: "Reset one lane cell to a fully inherited hold (note and all \
            controls), like tracker backspace. One undo snapshot only when the \
            cell differs.",
        request_example: r#"{"pattern_id": 1, "step": 0, "lane": "melody"}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "step": 0, "lane": "melody", "changed": true, "summary": "Cleared melody step 0 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "clear_step_timing",
        description: "Clear a step's speed, meter and step-denominator overrides \
            (all inherited again), like backspace on the control column. One \
            undo snapshot only when any override was set.",
        request_example: r#"{"pattern_id": 1, "step": 4}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "step": 4, "changed": true, "summary": "Cleared timing of step 4 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "delete_step_range",
        description: "Clear the named lanes over start_step..=end_step; with \
            include_timing the steps' timing overrides go too, except step 0's \
            timing always survives. An empty lanes list is refused unless \
            include_timing is set. Always takes one undo snapshot and marks \
            dirty, like the manual block delete.",
        request_example: r#"{"pattern_id": 1, "start_step": 0, "end_step": 3, "lanes": ["melody", "bass"], "include_timing": true}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "start_step": 0, "end_step": 3, "lanes": ["melody", "bass"], "include_timing": true, "summary": "Deleted steps 0-3 of pattern \"Lead\" and timing"}"#,
    },
    OperationSpec {
        name: "transpose_step_range",
        description: "Transpose pitched notes in the named lanes over \
            start_step..=end_step by delta, clamped to 0..59 (changed_count \
            says how many actually moved). Carve-out: NO undo snapshot, dirty \
            only when a pitch moves, and refused (forbidden) while playing.",
        request_example: r#"{"pattern_id": 1, "start_step": 0, "end_step": 3, "lanes": ["melody"], "delta": 1}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "start_step": 0, "end_step": 3, "lanes": ["melody"], "delta": 1, "changed_count": 2, "summary": "Transposed steps 0-3 of pattern \"Lead\" by +1"}"#,
    },
    OperationSpec {
        name: "set_step_timing",
        description: "Set/clear step timing overrides field by field: absent \
            leaves a field, null clears it, a value sets it (speed 120..432, \
            meter {num, den} of the nine legal meters at step 0 only, \
            step_denominator one of 4, 6, 8, 12, 16, 24, 48). One undo snapshot \
            when anything changes; the result carries the resulting values.",
        request_example: r#"{"pattern_id": 1, "step": 0, "speed": 200, "meter": {"num": 3, "den": 4}, "step_denominator": 8}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "step": 0, "speed": 200, "meter": {"num": 3, "den": 4}, "step_denominator": 8, "changed": true, "summary": "Set timing of step 0 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "set_lane_controls",
        description: "Set/clear one lane cell's tone/volume/gate overrides field \
            by field (absent leaves, null clears): tone is a library tone id, \
            volume 1..7, gate 1..16. One undo snapshot when anything changes; \
            the result carries the resulting values.",
        request_example: r#"{"pattern_id": 1, "step": 0, "lane": "melody", "tone": 3, "volume": 6, "gate": null}"#,
        response_example: r#"{"pattern_id": 1, "name": "Lead", "step": 0, "lane": "melody", "tone": 3, "volume": 6, "gate": null, "changed": true, "summary": "Set melody controls at step 0 of pattern \"Lead\""}"#,
    },
    OperationSpec {
        name: "cycle_song_bpm",
        description: "Cycle the song-default tempo by delta steps through the \
            allowed speeds (360, 312, 276, 240, 216, 192, 168, 156; wraps). \
            Clears the stored preset, takes one undo snapshot, marks dirty, \
            and stops a running song transport. delta 0 answers \
            validation_failed.",
        request_example: r#"{"delta": 1}"#,
        response_example: r#"{"previous_speed": 216, "speed": 192, "bpm": 150, "previous_bpm": 133, "summary": "Set song BPM to 150"}"#,
    },
];

/// The names of every operation the API dispatches, in reference order,
/// derived from the tables so the two can never drift apart.
pub fn operation_names() -> Vec<&'static str> {
    OPERATIONS
        .iter()
        .chain(super::reference_library::LIBRARY_OPERATIONS.iter())
        .chain(super::reference_app::APP_OPERATIONS.iter())
        .chain(super::reference_batch::BATCH_OPERATIONS.iter())
        .map(|spec| spec.name)
        .collect()
}

const ERROR_TABLE: &str = "\
| HTTP | code | meaning |\n\
| 400 | validation_failed | malformed JSON or payload, bad request line |\n\
| 401 | unauthorized | missing or wrong bearer token |\n\
| 403 | forbidden | Host/Origin guard rejection |\n\
| 404 | unknown_operation | no such operation name |\n\
| 404 | not_found | path is not /op/<operation>, or the named resource does not exist |\n\
| 405 | method_not_allowed | only POST is accepted |\n\
| 409 | confirmation_needed | a destructive call lacked its confirm flag; nothing changed |\n\
| 413 | payload_too_large | body over the 1048576-byte (1 MiB) cap |\n\
| 431 | headers_too_large | header block over 16 KiB |\n\
| 500 | io_error | the workspace or dispatcher failed |\n";

/// Build the full operation reference text for one run addendum.
pub fn operation_reference() -> String {
    let mut out = String::new();
    out.push_str("# BGMrat operation API reference (generated)\n\n");
    out.push_str(
        "The app serves a localhost HTTPS API. Per launch it binds an ephemeral\n\
         127.0.0.1 port and generates a self-signed certificate plus a bearer token.\n\
         The facts arrive through environment variables:\n\n\
         - BGMRAT_API_URL — base URL, e.g. https://127.0.0.1:51234\n\
         - BGMRAT_API_TOKEN — the bearer token every request must present\n\
         - BGMRAT_API_CACERT — path to the launch's PEM certificate for the CLI/curl to trust\n\
         - BGMRAT_API_CLI — absolute path of the Python CLI materialized for this run\n\n\
         Rules: POST only, one request per connection (Connection: close), JSON object\n\
         bodies capped at 1048576 bytes (1 MiB), requests execute one at a time on the\n\
         app's UI thread. Present `Authorization: Bearer <token>` on every call; the\n\
         token is the real control. The CLI trusts the launch certificate with\n\
         hostname checking (curl fallback: prefer --cacert; -k is loopback only).\n\
         Song files are gzip-compressed: never edit them directly, use this API.\n\n",
    );
    out.push_str(
        "Example call (bash, preferred CLI):\n\n\
         python \"$BGMRAT_API_CLI\" op get_song\n\n\
         The CLI prints a result as compact JSON and failures as \
         `code: message` on stderr (exit 3 for confirmation_needed, 1 for \
         other API rejections, 2 when the call never reached the app). \
         `op <name> [payload|-]` calls any operation below; `--json` \
         prints the full envelope.\n\n\
         Fallback without Python (curl):\n\n\
         curl --cacert \"$BGMRAT_API_CACERT\" \\\n\
           -H \"Authorization: Bearer $BGMRAT_API_TOKEN\" \\\n\
           -H \"Content-Type: application/json\" \\\n\
           --data-binary '{\"pattern_id\": 1, \"name\": \"Lead\"}' \\\n\
           \"$BGMRAT_API_URL/op/rename_pattern\"\n\n",
    );
    out.push_str(
        "Envelope: success is HTTP 200 with {\"ok\": true, \"result\": {...}}; failure is\n\
         {\"ok\": false, \"error\": {\"code\": \"...\", \"message\": \"...\"}} with the HTTP\n\
         status from this table:\n\n",
    );
    out.push_str(ERROR_TABLE);
    out.push_str("\nOperations (POST /op/<operation>):\n");
    for spec in OPERATIONS
        .iter()
        .chain(super::reference_library::LIBRARY_OPERATIONS.iter())
        .chain(super::reference_app::APP_OPERATIONS.iter())
        .chain(super::reference_batch::BATCH_OPERATIONS.iter())
    {
        out.push_str(&format!(
            "\n## {}\n\n{}\n\nRequest JSON:\n\n{}\n\nResult JSON:\n\n{}\n",
            spec.name, spec.description, spec.request_example, spec.response_example
        ));
    }
    out
}
