//! The generated operation reference: pure text, listing exactly the
//! implemented operations and nothing ticket 04+ has not migrated yet.

use serde_json::json;

use super::TestRequest;
use crate::ui::api::parse::parse_operation;
use crate::ui::api::{ApiRejection, operation_names, operation_reference};

#[test]
fn reference_lists_every_implemented_operation_and_the_envelope() {
    let text = operation_reference();
    for name in [
        "list_songs",
        "rename_pattern",
        "delete_pattern",
        "new_song",
        "open_song",
        "save_song",
        "save_song_as",
        "rename_song",
        "delete_song",
        "set_song_metadata",
        "new_pattern",
        "copy_pattern",
        "move_pattern",
        "toggle_regen_row",
        "set_pattern_layout",
        "set_chord_span",
        "delete_chord_span",
        "insert_arrangement_reference",
        "replace_arrangement_reference",
        "duplicate_arrangement_slot",
        "duplicate_arrangement_slot_as_pattern",
        "remove_arrangement_slot",
        "move_arrangement_slot",
        "set_play_range",
        "reset_play_range",
        "cycle_song_bpm",
        "set_step_lane_note",
        "clear_step_lane",
        "clear_step_timing",
        "delete_step_range",
        "transpose_step_range",
        "set_step_timing",
        "set_lane_controls",
        "get_library",
        "get_song_generator",
        "get_song_duration",
        "analyze_song",
        "update_generator",
        "add_library_item",
        "copy_library_item",
        "delete_library_item",
        "move_library_item",
        "rename_library_item",
        "reset_library",
        "update_preset",
        "update_tone",
        "update_instrument",
        "set_bass_cell",
        "copy_bass_basic_to_final",
        "set_drum_cell",
        "set_drum_rows",
        "set_rhythm_cell",
        "set_chord_bars",
        "add_chord_entry",
        "delete_chord_entry",
        "set_chord_entry_loc",
        "toggle_chord_entry_kind",
        "set_chord_entry_repeat",
        "set_chord_entry_role",
        "set_chord_entry_mask",
        "create_chord_progression",
        "generate_song",
        "generate_pattern",
        "regenerate_pattern",
        "regenerate_arrangement_slot",
        "rebuild_pattern",
        "commit_transpose",
        "start_song_playback",
        "start_tracker_playback",
        "stop_playback",
        "get_playback",
        "set_song_looping",
        "get_settings",
        "get_song",
        "set_input_octave",
        "list_templates",
        "create_template",
        "rename_template",
        "delete_template",
        "save_template_from_song",
        "apply_template",
        "export_song",
        "undo",
        "redo",
        "apply_ops",
    ] {
        assert!(text.contains(name), "reference names {name}:\n{text}");
    }
    for needle in [
        "BGMRAT_API_URL",
        "BGMRAT_API_TOKEN",
        "BGMRAT_API_CACERT",
        "BGMRAT_API_CLI",
        "python \"$BGMRAT_API_CLI\" op get_song",
        "--cacert",
        "Authorization: Bearer",
        "\"ok\": true",
        "\"ok\": false",
        "confirmation_needed",
        "validation_failed",
        "not_found",
        "forbidden",
        "unknown_operation",
        "payload_too_large",
        "Connection: close",
        "1048576",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
    // The CLI example is taught before the curl fallback.
    let cli_at = text
        .find("python \"$BGMRAT_API_CLI\"")
        .expect("CLI example");
    let curl_at = text.find("curl --cacert").expect("curl fallback");
    assert!(cli_at < curl_at, "CLI must precede curl:\n{text}");
    // No operation wears this name; the reference must not invent it.
    for unimplemented in ["toggle_playback"] {
        assert!(
            !text.contains(unimplemented),
            "reference must not mention unimplemented {unimplemented}"
        );
    }
}

#[test]
fn reference_operation_table_matches_the_dispatchable_set() {
    assert_eq!(
        operation_names(),
        vec![
            "list_songs",
            "rename_pattern",
            "new_song",
            "open_song",
            "save_song",
            "save_song_as",
            "rename_song",
            "delete_song",
            "delete_pattern",
            "set_song_metadata",
            "new_pattern",
            "copy_pattern",
            "move_pattern",
            "toggle_regen_row",
            "set_pattern_layout",
            "set_chord_span",
            "delete_chord_span",
            "insert_arrangement_reference",
            "replace_arrangement_reference",
            "duplicate_arrangement_slot",
            "duplicate_arrangement_slot_as_pattern",
            "remove_arrangement_slot",
            "move_arrangement_slot",
            "set_play_range",
            "reset_play_range",
            "set_step_lane_note",
            "clear_step_lane",
            "clear_step_timing",
            "delete_step_range",
            "transpose_step_range",
            "set_step_timing",
            "set_lane_controls",
            "cycle_song_bpm",
            "get_library",
            "get_song_generator",
            "get_song_duration",
            "analyze_song",
            "update_generator",
            "add_library_item",
            "copy_library_item",
            "delete_library_item",
            "move_library_item",
            "rename_library_item",
            "reset_library",
            "update_preset",
            "update_tone",
            "update_instrument",
            "set_bass_cell",
            "copy_bass_basic_to_final",
            "set_drum_cell",
            "set_drum_rows",
            "set_rhythm_cell",
            "set_chord_bars",
            "add_chord_entry",
            "delete_chord_entry",
            "set_chord_entry_loc",
            "toggle_chord_entry_kind",
            "set_chord_entry_repeat",
            "set_chord_entry_role",
            "set_chord_entry_mask",
            "create_chord_progression",
            "generate_song",
            "generate_pattern",
            "regenerate_pattern",
            "regenerate_arrangement_slot",
            "rebuild_pattern",
            "commit_transpose",
            "start_song_playback",
            "start_tracker_playback",
            "stop_playback",
            "get_playback",
            "set_song_looping",
            "get_settings",
            "get_song",
            "set_input_octave",
            "list_templates",
            "create_template",
            "rename_template",
            "delete_template",
            "save_template_from_song",
            "apply_template",
            "export_song",
            "undo",
            "redo",
            "apply_ops",
        ]
    );
    for name in operation_names() {
        // A payload-validation failure proves the name reached dispatch
        // parsing; an unknown-operation rejection would mean table drift.
        // A non-object body is invalid for every operation, list_songs too.
        let error = parse_operation(name, &json!([1, 2, 3]))
            .expect_err("probe payload is invalid for every operation");
        assert_ne!(
            error.code(),
            "unknown_operation",
            "{name} is listed but not dispatchable"
        );
    }
    let error = parse_operation("toggle_playback", &json!({})).expect_err("not implemented");
    assert_eq!(error.code(), "unknown_operation");
    assert_eq!(error.status(), 404);
}

#[test]
fn reference_examples_parse_to_their_operations() {
    let endpoint = super::started_app().endpoint;
    let text = operation_reference();
    for (operation, body) in [
        ("list_songs", "{}"),
        ("rename_pattern", "{\"pattern_id\": 1, \"name\": \"Lead\"}"),
        ("delete_pattern", "{\"pattern_id\": 1, \"confirm\": true}"),
        ("new_song", "{\"discard\": true}"),
        ("open_song", "{\"name\": \"anthem\", \"discard\": true}"),
        ("save_song", "{}"),
        (
            "save_song_as",
            "{\"name\": \"anthem2\", \"overwrite\": true}",
        ),
        (
            "rename_song",
            "{\"name\": \"anthem\", \"new_name\": \"anthem2\"}",
        ),
        ("delete_song", "{\"name\": \"anthem\", \"confirm\": true}"),
        (
            "set_song_metadata",
            "{\"title\": \"Anthem\", \"author\": \"Rat\"}",
        ),
        ("new_pattern", "{\"name\": \"Lead\"}"),
        ("copy_pattern", "{\"pattern_id\": 1}"),
        ("move_pattern", "{\"pattern_id\": 1, \"to_index\": 2}"),
        (
            "toggle_regen_row",
            "{\"pattern_id\": 1, \"lane\": \"bass\"}",
        ),
        (
            "set_pattern_layout",
            "{\"pattern_id\": 1, \"layout\": {\"sub\": true, \"drums\": true, \"reverb\": false}}",
        ),
        (
            "set_chord_span",
            "{\"pattern_id\": 1, \"loc\": 8, \"notes\": \"209019030909\", \"base\": null}",
        ),
        ("delete_chord_span", "{\"pattern_id\": 1, \"loc\": 8}"),
        (
            "insert_arrangement_reference",
            "{\"pattern_id\": 1, \"slot\": 0}",
        ),
        (
            "replace_arrangement_reference",
            "{\"pattern_id\": 1, \"slot\": 0}",
        ),
        ("duplicate_arrangement_slot", "{\"slot\": 0}"),
        ("duplicate_arrangement_slot_as_pattern", "{\"slot\": 0}"),
        ("remove_arrangement_slot", "{\"slot\": 1}"),
        ("move_arrangement_slot", "{\"slot\": 0, \"to\": 2}"),
        ("set_play_range", "{\"play_start\": 1, \"play_end\": 3}"),
        ("reset_play_range", "{}"),
        ("cycle_song_bpm", "{\"delta\": 1}"),
        (
            "set_step_lane_note",
            "{\"pattern_id\": 1, \"step\": 0, \"lane\": \"melody\", \"note\": 36}",
        ),
        (
            "clear_step_lane",
            "{\"pattern_id\": 1, \"step\": 0, \"lane\": \"melody\"}",
        ),
        ("clear_step_timing", "{\"pattern_id\": 1, \"step\": 4}"),
        (
            "delete_step_range",
            "{\"pattern_id\": 1, \"start_step\": 0, \"end_step\": 3, \"lanes\": [\"melody\", \"bass\"], \"include_timing\": true}",
        ),
        (
            "transpose_step_range",
            "{\"pattern_id\": 1, \"start_step\": 0, \"end_step\": 3, \"lanes\": [\"melody\"], \"delta\": 1}",
        ),
        (
            "set_step_timing",
            "{\"pattern_id\": 1, \"step\": 0, \"speed\": 200, \"meter\": {\"num\": 3, \"den\": 4}, \"step_denominator\": 8}",
        ),
        (
            "set_lane_controls",
            "{\"pattern_id\": 1, \"step\": 0, \"lane\": \"melody\", \"tone\": 3, \"volume\": 6, \"gate\": null}",
        ),
        ("get_library", "{}"),
        ("get_song_generator", "{}"),
        ("get_song_duration", "{}"),
        ("analyze_song", "{}"),
        ("update_generator", "{\"speed\": 240}"),
        ("add_library_item", "{\"kind\": \"tones\"}"),
        ("copy_library_item", "{\"kind\": \"tones\", \"id\": 2}"),
        ("delete_library_item", "{\"kind\": \"tones\", \"id\": 2}"),
        (
            "move_library_item",
            "{\"kind\": \"tones\", \"id\": 2, \"to_index\": 0}",
        ),
        (
            "rename_library_item",
            "{\"kind\": \"tones\", \"id\": 2, \"name\": \"Lead square\"}",
        ),
        ("reset_library", "{}"),
        (
            "update_preset",
            "{\"id\": 0, \"speed\": 240, \"melo_use16\": false}",
        ),
        (
            "update_tone",
            "{\"id\": 2, \"wave\": \"S\", \"sustain\": 80}",
        ),
        ("update_instrument", "{\"id\": 0, \"velocity\": 90}"),
        (
            "set_bass_cell",
            "{\"id\": 0, \"final_row\": false, \"column\": 0, \"value\": 4}",
        ),
        ("copy_bass_basic_to_final", "{\"id\": 0}"),
        (
            "set_drum_cell",
            "{\"id\": 0, \"final_row\": false, \"column\": 0, \"value\": 1}",
        ),
        (
            "set_drum_rows",
            "{\"id\": 0, \"basic\": [1,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null], \"final\": [null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null]}",
        ),
        ("set_rhythm_cell", "{\"id\": 0, \"column\": 0, \"cell\": 0}"),
        ("set_chord_bars", "{\"id\": 0, \"bars\": 4}"),
        ("add_chord_entry", "{\"id\": 0, \"at_index\": 0}"),
        ("delete_chord_entry", "{\"id\": 0, \"index\": 1}"),
        (
            "set_chord_entry_loc",
            "{\"id\": 0, \"index\": 1, \"loc\": 16}",
        ),
        ("toggle_chord_entry_kind", "{\"id\": 0, \"index\": 1}"),
        (
            "set_chord_entry_repeat",
            "{\"id\": 0, \"index\": 2, \"target\": 0}",
        ),
        (
            "set_chord_entry_role",
            "{\"id\": 0, \"index\": 0, \"cell\": 0, \"role\": \"3\"}",
        ),
        (
            "set_chord_entry_mask",
            "{\"id\": 0, \"index\": 0, \"notes\": \"209019030909\"}",
        ),
        (
            "create_chord_progression",
            "{\"name\": \"Custom\", \"bars\": 2, \"entries\": [{\"loc\": 0, \"notes\": \"209019030909\"}, {\"loc\": 16, \"repeat\": 0}]}",
        ),
        (
            "generate_song",
            "{\"generator\": {\"preset\": 0, \"seed\": 123456789, \"bars\": 8, \"share_identical\": true, \"speed\": 216, \"meter\": {\"num\": 4, \"den\": 4}, \"step\": 16, \"chord\": 0, \"bass\": 4, \"bass_quantize\": 14, \"bass_final_bar\": 8, \"drums\": 4, \"drums_final_bar\": 4, \"melo_tone\": 11, \"sub_tone\": 11, \"melo_lowest_note\": 28, \"melo_density\": 2, \"melo_use16\": true, \"transpose\": 0, \"layout\": {\"sub\": true, \"drums\": true, \"reverb\": false}}}",
        ),
        (
            "generate_pattern",
            "{\"seed\": 42, \"pattern_chord\": 0, \"pattern_entry\": 0, \"params\": {\"preset\": 0, \"share_identical\": true, \"speed\": 216, \"meter\": {\"num\": 4, \"den\": 4}, \"step\": 16, \"chord\": 0, \"bass\": 4, \"bass_quantize\": 14, \"bass_final_bar\": 8, \"drums\": 4, \"drums_final_bar\": 4, \"melo_tone\": 11, \"sub_tone\": 11, \"melo_lowest_note\": 28, \"melo_density\": 2, \"melo_use16\": true, \"transpose\": 0, \"layout\": {\"sub\": true, \"drums\": true, \"reverb\": false}}, \"timing\": {\"speed\": 216, \"meter\": {\"num\": 4, \"den\": 4}, \"step\": 16}}",
        ),
        (
            "regenerate_pattern",
            "{\"pattern_id\": 1, \"seed\": 42, \"overrides\": {\"melo_density\": 4, \"bass_row\": \"final\", \"layout\": {\"sub\": true, \"drums\": false, \"reverb\": false}}, \"freeze\": [1, \"timing\"]}",
        ),
        (
            "regenerate_arrangement_slot",
            "{\"slot\": 9, \"seed\": 42, \"overrides\": {\"bass_row\": \"final\", \"layout\": {\"sub\": true, \"drums\": false, \"reverb\": false}}, \"freeze\": [1, \"timing\"]}",
        ),
        ("rebuild_pattern", "{\"pattern_id\": 1}"),
        (
            "commit_transpose",
            "{\"transpose\": 2, \"keep_notes\": true}",
        ),
        ("start_song_playback", "{}"),
        ("start_tracker_playback", "{}"),
        ("stop_playback", "{}"),
        ("get_playback", "{}"),
        ("set_song_looping", "{\"looping\": false}"),
        ("get_settings", "{}"),
        ("get_song", "{}"),
        ("set_input_octave", "{\"input_octave\": 4}"),
        ("list_templates", "{}"),
        ("create_template", "{\"name\": \"Kit\"}"),
        (
            "rename_template",
            "{\"name\": \"Kit\", \"new_name\": \"Kit2\"}",
        ),
        ("delete_template", "{\"name\": \"Kit\", \"confirm\": true}"),
        (
            "save_template_from_song",
            "{\"name\": \"Kit\", \"overwrite\": true}",
        ),
        ("apply_template", "{\"name\": \"Kit\"}"),
        ("export_song", "{}"),
        ("undo", "{}"),
        ("redo", "{}"),
        (
            "apply_ops",
            "{\"ops\": [{\"op\": \"rename_pattern\", \"payload\": {\"pattern_id\": 1, \"name\": \"Lead\"}}]}",
        ),
    ] {
        assert!(text.contains(operation), "example section for {operation}");
        let request = TestRequest::post(&endpoint, operation, body);
        assert!(request.render().contains(&format!("/op/{operation} ")));
        let parsed = parse_operation(
            operation,
            &serde_json::from_str(body).expect("example JSON"),
        );
        assert!(parsed.is_ok(), "{operation} example parses: {parsed:?}");
    }
}

#[test]
fn reference_documents_regenerate_seed_conflict_dry_run_and_effective_seed() {
    let text = operation_reference();
    for needle in [
        "explicit candidate seed verbatim",
        "seed with a non-null keep_seed rejects as a conflict naming both fields",
        "dry_run (boolean, default false)",
        "dry_run: true",
        "changed: false",
        "candidate: {melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets, warnings}",
        "no snapshot, dirty mark, playback stop, marker clear, tracker refresh, summary or chat-history entry",
        "effective top-level seed",
        "changed is always false (document not changed)",
        "a stored cell counts when its note is a pitch or a drum key",
        "holds and rests are not onsets",
        "except lanes kept verbatim by freeze",
        "the reverb lane is deliberately excluded",
        "candidate key echoing the identical candidate object the preview of the same seed promised",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn reference_documents_regenerate_overrides_freeze_and_post_freeze_candidates() {
    let text = operation_reference();
    for needle in [
        "partial overlay",
        "omitted keys keep the baseline",
        "origin params and rows",
        "current generator values and basic/basic rows",
        "bass_row",
        "drums_row",
        "complete layout",
        "unknown layout keys",
        "null values inside the object",
        "excluded keys (seed, chord, entries, preset, share_identical",
        "melo_density/melo_use16/melo_lowest_note",
        "naming overrides.<field>",
        "channel selectors 1-4",
        "four displayed tracker lanes",
        "Channel resolution uses the source layout even when overrides.layout is supplied",
        "duplicates after channel-to-lane resolution reject",
        "naming freeze",
        "frozen timing copies stored per-step speed/meter/step",
        "frozen melody is the melody input",
        "NoMelody",
        "post-freeze candidate",
        "result pattern's layout field",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn reference_documents_regenerate_arrangement_slot_contract() {
    let text = operation_reference();
    for needle in [
        "same seed/keep_seed/dry_run/overrides/freeze payload",
        "count == 1",
        "in place with the same id and name",
        "count > 1",
        "max(existing pattern ids)+1",
        "<source name>*",
        "repoints only the target slot",
        "prospective clone identity",
        "unique-source warnings use the source identity",
        "dry_run: true, changed: false, candidate: {melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets, warnings}",
        "the candidate key echoes the identical candidate object the preview of the same seed promised",
        "Regenerated pattern \"<name>\" at arrangement slot <slot>",
        "one undo snapshot",
        "undo/redo restores the pool",
        "channel selectors 1-4",
        "apply_ops",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn reference_documents_library_chord_entry_symbols() {
    let text = operation_reference();
    for needle in [
        "library.chords[].entries[].symbol",
        "explicit base",
        "derived root",
        "repeat chain",
        "null only for malformed entries",
        "encoding time only",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn reference_documents_generate_song_stored_block() {
    let text = operation_reference();
    for needle in [
        "The `generator` field is optional",
        "absent or null generates from the song's current stored generator block",
        "the same block get_song_generator reads and the overlay generates from",
        "no read-and-resend round trip",
        "uses the block an earlier update_generator entry just stored",
        "validated exactly like an explicit one",
        "the same message an explicit block would give and changes nothing",
        "committed as the song defaults on success; the stored-block path commits nothing new",
        "Resolution happens at execution, not parse",
        "needs \"confirm\": true in both modes",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn reference_documents_get_song_pattern_chord() {
    let text = operation_reference();
    for needle in [
        "document.patterns[].chord",
        "lowest-loc chord span",
        "same rule and field name as analyze_song.patterns[].chord",
        "null only when the pattern has no chord spans",
        "encoding time only",
        "never stored in the song file",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
}

#[test]
fn rejection_statuses_match_the_documented_table() {
    let cases: [(ApiRejection, u16, &str); 5] = [
        (ApiRejection::unauthorized(), 401, "unauthorized"),
        (ApiRejection::forbidden("no"), 403, "forbidden"),
        (
            ApiRejection::unknown_operation("x"),
            404,
            "unknown_operation",
        ),
        (ApiRejection::payload_too_large(), 413, "payload_too_large"),
        (
            ApiRejection::validation_failed("bad"),
            400,
            "validation_failed",
        ),
    ];
    for (rejection, status, code) in cases {
        assert_eq!(rejection.status(), status);
        assert_eq!(rejection.code(), code);
    }
}
