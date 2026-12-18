//! The library and generator section of the generated operation
//! reference (ticket 06), split from [`super::reference`] to keep both
//! files within the size ceiling. `operation_names` and the reference
//! builder chain this table after the older one.

use super::reference::OperationSpec;

/// Every library/generator operation the API dispatches today.
pub const LIBRARY_OPERATIONS: &[OperationSpec] = &[
    OperationSpec {
        name: "get_library",
        description: "Read the open song's whole embedded library (presets, chords, \
            bass, drums, rhythms, tones, instruments) in the file format's \
            spelling. Every library.chords[].entries[].symbol is additive and \
            API-only: a notes entry decodes its mask with the \
            shared chord decoder using its explicit base when present, else \
            the mask's derived root (last 2 cell, else C); a repeat entry \
            resolves its repeat chain to the target mask and uses the target's \
            base; symbol is null only for malformed entries (missing \
            notes/repeat, out-of-range target, cyclic chain, missing/invalid \
            mask) and is '<Note><quality>' sharp-spelled (C, Am, Dm7). It is \
            computed at encoding time only and never stored in the library or \
            song files; all other library fields and families are unchanged. \
            Read-only: no summary, no state change.",
        request_example: "{}",
        response_example: r#"{"library": {"presets": [{"id": 0, "name": "Preset 1", "speed": 216, "chord": 0, "bass": 4, "bass_quantize": 14, "drums": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 2, "melo_use16": true, "layout": {"sub": true, "drums": true, "reverb": false}}], "chords": [{"id": 24, "name": "Custom", "bars": 8, "entries": [{"loc": 0, "notes": "109039090209", "symbol": "Am"}, {"loc": 16, "repeat": 0, "symbol": "Am"}]}], "bass": [], "drums": [], "rhythms": [], "tones": [], "instruments": []}}"#,
    },
    OperationSpec {
        name: "get_song_generator",
        description: "Read the open song's generator block (seed, bars, tempo and the \
            library ids the generator uses) beside a top-level bpm derived from \
            the song-default speed alone. The generator object itself is \
            unchanged and round-trippable. Read-only: no summary.",
        request_example: "{}",
        response_example: r#"{"generator": {"preset": 0, "seed": 123456789, "bars": 8, "share_identical": true, "speed": 216, "meter": {"num": 4, "den": 4}, "step": 16, "chord": 0, "bass": 4, "bass_quantize": 14, "bass_final_bar": 8, "drums": 4, "drums_final_bar": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 2, "melo_use16": true, "transpose": 0, "layout": {"sub": true, "drums": true, "reverb": false}}, "bpm": 133}"#,
    },
    OperationSpec {
        name: "get_song_duration",
        description: "Read the open song's duration over its configured play range: \
            song-default bpm, speed, meter and step, the theoretical \
            seconds_per_bar, and estimated_seconds measured from the compiled \
            slot tick offsets, so per-step speed/step overrides count exactly \
            as they play. has_timing_overrides is true when any pattern inside \
            the play range carries a speed or step override (meter overrides \
            do not count). Read-only: no summary. No open song answers \
            not_found; an empty arrangement, an inconsistent play range, or a \
            song that does not compile answers validation_failed naming the \
            failure, never a fabricated estimate.",
        request_example: "{}",
        response_example: r#"{"bpm": 120, "speed": 240, "meter": {"num": 4, "den": 4}, "step": 16, "seconds_per_bar": 2.0, "play_start": 0, "play_end": 9, "play_range_bars": 10, "estimated_seconds": 20.0, "looping": true, "has_timing_overrides": false}"#,
    },
    OperationSpec {
        name: "analyze_song",
        description: "Read the open song's arrangement diagnostics in four sections. \
            duration is the exact get_song_duration object, or null when the \
            arrangement is empty, the play range is invalid, or the song does not \
            compile (the rest of the read still succeeds). patterns lists every pool \
            pattern in pool order with id, name, its lowest chord span decoded to a \
            symbol like C, Am or Dm7 (null when it has no spans), the count of \
            stored melody pitch notes, their sorted distinct pitches, and at most \
            one melody warning: the shipped empty/single-pitch/sparse strings plus \
            an analysis-only concentrated-onsets category for healthy melodies whose \
            onsets all fall in steps 0-4. arrangement lists each slot with its \
            pattern name (\"\" when dangling) and drum_fill, true only when the \
            pattern's generation provenance chose the final drum row and the \
            generation layout activated drums. loop_seam is {from_slot, to_slot, \
            warning} only when looping is on, the play range is valid, both seam \
            patterns have chord spans, and the departing last span and arriving \
            first span decode equal; null otherwise. Read-only: no summary, no \
            snapshot, no dirty mark.",
        request_example: "{}",
        response_example: r#"{"duration": {"bpm": 120, "speed": 240, "meter": {"num": 4, "den": 4}, "step": 16, "seconds_per_bar": 2.0, "play_start": 0, "play_end": 0, "play_range_bars": 1, "estimated_seconds": 2.0, "looping": true, "has_timing_overrides": false}, "patterns": [{"id": 1, "name": "Lead", "chord": "Am", "melody_onsets": 6, "melody_pitches": [30, 32, 33, 35], "warnings": []}], "arrangement": [{"slot": 0, "pattern_id": 1, "name": "Lead", "drum_fill": true}], "loop_seam": null}"#,
    },
    OperationSpec {
        name: "update_generator",
        description: "Partially update the open song's generator block: name only the \
            fields to change (seed, bars, share_identical, speed, meter, step, \
            chord, bass, bass_quantize, bass_final_bar, drums, drums_final_bar, \
            melo_tone, sub_tone, melo_lowest_note, melo_density, melo_use16, \
            transpose, layout, preset). Absent fields stay unchanged, and null \
            on any field except preset also means unchanged; naming other \
            fields never clears preset. preset is triple-state: absent keeps \
            it, null clears it, a value sets it (the id must exist in the \
            library). meter and layout are whole objects only (a partial \
            meter is rejected; only the 6 legal layouts are accepted). The \
            whole request is validated before anything is applied: any bad \
            field rejects the call, applies nothing, and names the field, and \
            every named library id (chord, bass, drums, melo_tone, sub_tone) \
            must exist. An empty or all-identical payload answers \
            changed:false with the full block and takes no snapshot; a change \
            takes one undo snapshot, marks dirty, and the result carries the \
            full resulting generator block nested under generator.",
        request_example: r#"{"speed": 240, "melo_density": 4}"#,
        response_example: r#"{"generator": {"preset": 0, "seed": 123456789, "bars": 8, "share_identical": true, "speed": 240, "meter": {"num": 4, "den": 4}, "step": 16, "chord": 0, "bass": 4, "bass_quantize": 14, "bass_final_bar": 8, "drums": 4, "drums_final_bar": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 4, "melo_use16": true, "transpose": 0, "layout": {"sub": true, "drums": true, "reverb": false}}, "changed": true, "summary": "Updated generator"}"#,
    },
    OperationSpec {
        name: "add_library_item",
        description: "Append a new item built with the Library page's own defaults to \
            kind (presets|chords|bass|drums|rhythms|tones|instruments). Chord \
            progressions refuse (forbidden) while the pattern pool is \
            non-empty; instruments refuse when all fifteen drum keys are taken. \
            One undo snapshot and dirty.",
        request_example: r#"{"kind": "tones"}"#,
        response_example: r#"{"kind": "tones", "id": 12, "name": "Tone 3", "index": 12, "summary": "Added tone \"Tone 3\""}"#,
    },
    OperationSpec {
        name: "copy_library_item",
        description: "Clone the item id of kind under a fresh id, named \"<name> copy\" \
            (instruments also take the smallest free drum key). One undo \
            snapshot and dirty; a missing id answers not_found.",
        request_example: r#"{"kind": "tones", "id": 2}"#,
        response_example: r#"{"kind": "tones", "id": 12, "source_id": 2, "name": "pure triangle copy", "source_name": "pure triangle", "index": 12, "summary": "Copied tone \"pure triangle\" to \"pure triangle copy\""}"#,
    },
    OperationSpec {
        name: "delete_library_item",
        description: "Delete the item id of kind. An item the song still references \
            refuses with validation_failed naming every blocker (nothing \
            changes, no snapshot); chord progressions refuse (forbidden) \
            while the pattern pool is non-empty. One undo snapshot and dirty.",
        request_example: r#"{"kind": "tones", "id": 2}"#,
        response_example: r#"{"kind": "tones", "id": 2, "name": "pure triangle", "index": 2, "summary": "Deleted tone \"pure triangle\""}"#,
    },
    OperationSpec {
        name: "move_library_item",
        description: "Move the item id of kind to to_index in list order. Same-index \
            is a no-op (changed: false, no snapshot, no summary); an index \
            past the list end answers validation_failed.",
        request_example: r#"{"kind": "tones", "id": 2, "to_index": 0}"#,
        response_example: r#"{"kind": "tones", "id": 2, "name": "pure triangle", "from": 2, "to": 0, "changed": true, "summary": "Moved tone \"pure triangle\" from 2 to 0"}"#,
    },
    OperationSpec {
        name: "rename_library_item",
        description: "Rename the item id of kind. Renaming to the current name is a \
            no-op (changed: false, no snapshot, no summary). Chord \
            progressions refuse (forbidden) while the pool is non-empty.",
        request_example: r#"{"kind": "tones", "id": 2, "name": "Lead square"}"#,
        response_example: r#"{"kind": "tones", "id": 2, "previous_name": "pure triangle", "name": "Lead square", "changed": true, "summary": "Renamed tone \"Lead square\""}"#,
    },
    OperationSpec {
        name: "reset_library",
        description: "Restore the built-in library items at their built-in ids, \
            keeping custom items. Refused (forbidden) while replacing the \
            chord progressions would edit them over a non-empty pattern pool. \
            One undo snapshot and dirty.",
        request_example: "{}",
        response_example: r#"{"summary": "Reset library to built-ins"}"#,
    },
    OperationSpec {
        name: "update_preset",
        description: "Set fields of preset id (absent or null leaves a field): speed \
            (one of the eight song speeds), chord, bass, bass_quantize \
            (12..15), drums, melo_tone, sub_tone, melo_lowest_note (28..33), \
            melo_density (0, 2 or 4), melo_use16, layout. Referenced ids must \
            exist in the library. One undo snapshot when anything changes; \
            the result carries the resulting preset.",
        request_example: r#"{"id": 0, "speed": 240, "melo_use16": false}"#,
        response_example: r#"{"preset": {"id": 0, "name": "Preset 1", "speed": 240, "chord": 0, "bass": 4, "bass_quantize": 14, "drums": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 2, "melo_use16": false, "layout": {"sub": true, "drums": true, "reverb": false}}, "changed": true, "summary": "Updated preset \"Preset 1\""}"#,
    },
    OperationSpec {
        name: "update_tone",
        description: "Set fields of tone id (absent or null leaves a field): name, \
            wave (\"P\", \"S\", \"T\" or \"N\"), attack/decay/release/vibrato \
            (0..240), sustain (0..100). One undo snapshot when anything \
            changes; the result carries the resulting tone.",
        request_example: r#"{"id": 2, "wave": "S", "sustain": 80}"#,
        response_example: r#"{"tone": {"id": 2, "name": "pure triangle", "wave": "S", "attack": 0, "decay": 0, "sustain": 80, "release": 0, "vibrato": 0}, "changed": true, "summary": "Updated tone \"pure triangle\""}"#,
    },
    OperationSpec {
        name: "update_instrument",
        description: "Set fields of instrument id (absent or null leaves a field): key \
            (1..15, free and unreferenced when changed), abbr, name, wave, \
            notes (non-empty pitches 0..59), decay (0..240), sustain (0..100), \
            velocity (0..100). One undo snapshot when anything changes; the \
            result carries the resulting instrument.",
        request_example: r#"{"id": 0, "velocity": 90}"#,
        response_example: r#"{"instrument": {"id": 0, "key": 1, "abbr": "BD", "name": "Bass Drum", "wave": "N", "notes": [36, 24], "decay": 8, "sustain": 0, "velocity": 90}, "changed": true, "summary": "Updated instrument \"Bass Drum\""}"#,
    },
    OperationSpec {
        name: "set_bass_cell",
        description: "Write one bass cell: value null (hold) or a degree 0..4, at \
            column 0..15 of the basic row (final_row false) or the final row. \
            One undo snapshot only when the cell changes.",
        request_example: r#"{"id": 0, "final_row": false, "column": 0, "value": 4}"#,
        response_example: r#"{"id": 0, "name": "Bass 1", "final_row": false, "column": 0, "value": 4, "changed": true, "summary": "Set basic cell 0 of bass pattern \"Bass 1\" to 4"}"#,
    },
    OperationSpec {
        name: "copy_bass_basic_to_final",
        description: "Copy a bass pattern's basic row over its final row. A no-op \
            (changed: false) when the rows already match.",
        request_example: r#"{"id": 0}"#,
        response_example: r#"{"id": 0, "name": "Bass 1", "changed": true, "summary": "Copied basic row to final row of bass pattern \"Bass 1\""}"#,
    },
    OperationSpec {
        name: "set_drum_cell",
        description: "Write one drum cell: value null (hold) or a drum key 1..15 that \
            an instrument maps, at column 0..15 of the basic row (final_row \
            false) or the final row. One undo snapshot only when it changes.",
        request_example: r#"{"id": 0, "final_row": false, "column": 0, "value": 1}"#,
        response_example: r#"{"id": 0, "name": "Drums 1", "final_row": false, "column": 0, "value": 1, "changed": true, "summary": "Set basic cell 0 of drum pattern \"Drums 1\" to key 1"}"#,
    },
    OperationSpec {
        name: "set_drum_rows",
        description: "Replace both 16-cell rows of drum pattern id (\"basic\" and \
            \"final\" arrays of nulls and mapped drum keys 1..15). One undo \
            snapshot when either row changes.",
        request_example: r#"{"id": 0, "basic": [1,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null], "final": [null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null]}"#,
        response_example: r#"{"id": 0, "name": "Drums 1", "basic": [1,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null], "final": [null,null,null,null,null,null,null,null,null,null,null,null,null,null,null,null], "changed": true, "summary": "Updated rows of drum pattern \"Drums 1\""}"#,
    },
    OperationSpec {
        name: "set_rhythm_cell",
        description: "Write one rhythm cell: cell null (hold), 0 (onset) or -1 (rest) \
            at column 0..15. One undo snapshot only when it changes.",
        request_example: r#"{"id": 0, "column": 0, "cell": 0}"#,
        response_example: r#"{"id": 0, "name": "Rhythm 1", "column": 0, "cell": 0, "changed": true, "summary": "Set rhythm cell 0 of \"Rhythm 1\" to onset"}"#,
    },
    OperationSpec {
        name: "set_chord_bars",
        description: "Set a chord progression's bars (1..256) with the bars-row rules: \
            a shrink or grow that would cut a span refuses with the page's \
            message. Chord edits refuse (forbidden) while the pattern pool \
            is non-empty. One undo snapshot when bars change.",
        request_example: r#"{"id": 0, "bars": 4}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "bars": 4, "changed": true, "summary": "Set bars of chord progression \"Progression 1\" to 4"}"#,
    },
    OperationSpec {
        name: "add_chord_entry",
        description: "Append a notes entry at the first free bar boundary at or after \
            entry at_index's bar, with the built-in mask. Refuses when no \
            boundary is free or the result would break a span.",
        request_example: r#"{"id": 0, "at_index": 0}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 1, "summary": "Added entry 1 to chord progression \"Progression 1\""}"#,
    },
    OperationSpec {
        name: "delete_chord_entry",
        description: "Delete entry index of a chord progression. Refuses the last \
            entry and entries another entry repeats, with the page's \
            messages. One undo snapshot and dirty.",
        request_example: r#"{"id": 0, "index": 1}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 1, "summary": "Deleted entry 1 from chord progression \"Progression 1\""}"#,
    },
    OperationSpec {
        name: "set_chord_entry_loc",
        description: "Move entry index to step loc (entries stay sorted; the result's \
            index is its new place). A loc outside the progression or one \
            leaving an empty/unordered span refuses with the page's message.",
        request_example: r#"{"id": 0, "index": 1, "loc": 16}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 1, "loc": 16, "changed": true, "summary": "Moved entry to step 16 in chord progression \"Progression 1\""}"#,
    },
    OperationSpec {
        name: "toggle_chord_entry_kind",
        description: "Flip entry index between a notes mask (the built-in mask) and a \
            repeat of entry 0. Entry 0 cannot become a repeat.",
        request_example: r#"{"id": 0, "index": 1}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 1, "to_repeat": true, "summary": "Set entry 1 of chord progression \"Progression 1\" to repeat"}"#,
    },
    OperationSpec {
        name: "set_chord_entry_repeat",
        description: "Point repeat entry index at entry target (an earlier entry with \
            a matching whole-bar span). Carve-out inherited from the page: \
            marks dirty, takes NO undo snapshot, summarises only when the \
            target actually changes.",
        request_example: r#"{"id": 0, "index": 2, "target": 0}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 2, "target": 0, "changed": true, "summary": "Set repeat target of entry 2 in chord progression \"Progression 1\" to 0"}"#,
    },
    OperationSpec {
        name: "set_chord_entry_role",
        description: "Set one cell (0..11) of entry index's notes mask to a role \
            digit (\"0\" unused, \"1\" required, \"2\" root, \"3\" tone, \"9\" \
            extension), adjusting the entry base like the mask strip. One \
            undo snapshot when the mask or base changes.",
        request_example: r#"{"id": 0, "index": 0, "cell": 0, "role": "3"}"#,
        response_example: r#"{"id": 0, "name": "Progression 1", "index": 0, "cell": 0, "role": "3", "changed": true, "summary": "Set role of cell 0 in entry 0 of chord progression \"Progression 1\""}"#,
    },
    OperationSpec {
        name: "set_chord_entry_mask",
        description: "Replace entry index's whole notes mask in one call with a \
            12-digit mask (\"0\" unused, \"1\" required, \"2\" root, \"3\" tone, \
            \"9\" extension) that needs at least one \"1\" or \"3\" cell; no root \
            cell is required and multi-root masks are applied as given. Refuses \
            while the pattern pool is non-empty, on repeat entries, and when an \
            explicit entry base cannot fit the new mask (the base is never \
            cleared or rewritten). The result is {changed, summary}: an \
            identical mask is changed:false with no undo snapshot; a change \
            takes one snapshot and marks dirty.",
        request_example: r#"{"id": 0, "index": 0, "notes": "209019030909"}"#,
        response_example: r#"{"changed": true, "summary": "Set mask of entry 0 in chord progression \"Progression 1\""}"#,
    },
    OperationSpec {
        name: "create_chord_progression",
        description: "Create a whole chord progression in one atomic call: name (any \
            string, no emptiness or uniqueness rule), bars (1..256) and a non-empty \
            entries array in strictly ascending loc order. Each entry is {loc, \
            notes} with a 12-cell mask that has at least one \"1\" or \"3\" cell \
            (no root cell required; multi-root masks legal) or {loc, repeat} \
            pointing at an earlier entry whose whole-bar source and target spans \
            match and are multiples of 16 steps. The id is auto-allocated and the \
            progression is appended to the chord library. Unknown fields \
            (including base) are ignored. Malformed masks and both/neither/null \
            notes/repeat reject at parse before the chord lock; otherwise the \
            lock refuses (forbidden) while the pattern pool is non-empty, then \
            validation rejects bars, empty entries, ordering, loc range, mask and \
            repeat-span errors naming bars or the 0-based entry index. Failure \
            creates nothing; success takes one undo snapshot, marks dirty and \
            returns the library-item-added shape with kind \"chords\".",
        request_example: r#"{"name": "Custom", "bars": 2, "entries": [{"loc": 0, "notes": "209019030909"}, {"loc": 16, "repeat": 0}]}"#,
        response_example: r#"{"kind": "chords", "id": 24, "name": "Custom", "index": 24, "summary": "Added chord progression \"Custom\""}"#,
    },
    OperationSpec {
        name: "generate_song",
        description: "Generate the whole song and commit the generator block as the \
            song defaults, replacing the pattern pool and arrangement exactly \
            like the overlay's Generate song. The `generator` field is \
            optional: absent or null generates from the song's current stored \
            generator block — the same block get_song_generator reads and the \
            overlay generates from — so after update_generator there is no \
            read-and-resend round trip; inside apply_ops a generate_song entry \
            without `generator` uses the block an earlier update_generator \
            entry just stored. The stored block is validated exactly like an \
            explicit one, so an invalid stored block rejects validation_failed \
            with the same message an explicit block would give and changes \
            nothing. An explicit full block keeps its verbatim behavior and is \
            committed as the song defaults on success; the stored-block path \
            commits nothing new. Resolution happens at execution, not parse. \
            Over a non-empty pool the call needs \"confirm\": true in both \
            modes. One undo snapshot and dirty; generator failures answer \
            validation_failed with the generator's message and change nothing. \
            The result always carries warnings (possibly empty): at most one \
            melody warning per generated pattern, in generated order, worded \
            \"pattern <id> (<name>): melody lane empty\", \"pattern <id> \
            (<name>): single-pitch melody\", or \"pattern <id> (<name>): \
            sparse melody (<n> onsets)\" for 2-3 onsets over at least two \
            pitches. Warnings never fail generation.",
        request_example: r#"{"confirm": true}"#,
        response_example: r#"{"patterns": 4, "bars": 8, "warnings": ["pattern 2 (Pattern 3): single-pitch melody"], "summary": "Generated song"}"#,
    },
    OperationSpec {
        name: "generate_pattern",
        description: "Generate one bar from progression pattern_chord entry \
            pattern_entry with params (a GeneratorParams block) at seed, \
            inserting a new pool pattern named \"Pattern {n+1}\" and an \
            arrangement reference. pool_index and arrangement_slot default \
            to appending. One undo snapshot and dirty.",
        request_example: r#"{"seed": 42, "pattern_chord": 0, "pattern_entry": 0, "params": {"preset": 0, "share_identical": true, "speed": 216, "meter": {"num": 4, "den": 4}, "step": 16, "chord": 0, "bass": 4, "bass_quantize": 14, "bass_final_bar": 8, "drums": 4, "drums_final_bar": 4, "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28, "melo_density": 2, "melo_use16": true, "transpose": 0, "layout": {"sub": true, "drums": true, "reverb": false}}, "timing": {"speed": 216, "meter": {"num": 4, "den": 4}, "step": 16}}"#,
        response_example: r#"{"pattern_id": 2, "name": "Pattern 2", "pool_index": 1, "arrangement_slot": 1, "summary": "Generated pattern \"Pattern 2\""}"#,
    },
    OperationSpec {
        name: "regenerate_pattern",
        description: "Regenerate pattern_id in place from its stored spans and origin settings (a pattern without an origin starts from the song generator \
            values and basic/basic rows). keep_seed false re-rolls the seed (origin seed + 1), true reuses it. Optional seed (unsigned 64-bit \
            integer, absent/null keeps the derived seed) uses an explicit candidate seed verbatim and stores it as the pattern's origin seed \
            on commit; seed with a non-null keep_seed rejects as a conflict naming both fields. Optional dry_run (boolean, default false) runs \
            the same validation and generation and returns {pattern_id, name, seed, dry_run: true, changed: false, candidate: {melody_onsets, \
            melody_pitches, bass_onsets, sub_onsets, drum_onsets, warnings}} with no snapshot, dirty mark, playback stop, marker clear, tracker \
            refresh, summary or chat-history entry; changed is always false (document not changed). Both commit and dry-run report the effective \
            top-level seed; candidate statistics and warnings are computed from the final post-freeze candidate and use the same shipped three \
            rules as commit. Counting is one rule for all four lanes: a stored cell counts when its note is a pitch or a drum key; holds and \
            rests are not onsets. The four counts are always present: a lane with no stored cells counts 0; a layout without the lane generates \
            no cells for it, except lanes kept verbatim by freeze, which count their stored cells even when the candidate's layout disables \
            that lane; frozen lanes count as stored and overridden rows as overridden, so preview numbers describe exactly what commit will \
            write (the reverb lane is deliberately excluded). Commit returns the same fields as today plus a candidate key echoing the \
            identical candidate object the preview of the same seed promised (candidate: {melody_onsets, melody_pitches, bass_onsets, \
            sub_onsets, drum_onsets, warnings}). \
            Optional overrides (object or null; absent/null/{} means no overrides) is a partial overlay: omitted keys keep the baseline, \
            which is the pattern's origin params and rows when it has an origin, else current generator values and basic/basic rows. It \
            accepts generator settings with the generator's names, types and ranges: bass, drums, bass_quantize, melo_tone, sub_tone, \
            melo_lowest_note, melo_density, melo_use16, transpose, and complete layout ({sub, drums, reverb} all three booleans, one of the six \
            legal layouts, no partial merge), plus distinct row choices bass_row and drums_row (each \"basic\" or \"final\"). The legacy \
            melo_density/melo_use16/melo_lowest_note payloads still work identically and those keys are now optional like every other key. \
            Unknown or excluded keys (seed, chord, entries, preset, share_identical, timing speed/meter/step, bass_final_bar, \
            drums_final_bar), null values inside the object, wrong types, out-of-range values, illegal or incomplete layouts, unknown layout \
            keys, and missing bass/drums/melo_tone/sub_tone library ids reject validation_failed naming overrides.<field> (or the inherited \
            baseline field context) before any mutation. Merged params are validated for ranges, layout and library references before \
            generation. Optional freeze (array or null; absent/null/[] freezes nothing) takes zero or more entries in any order: lane/timing names \
            melody, bass, sub, drums, reverb, timing, or integer channel selectors 1-4 resolved from the source pattern's four displayed \
            tracker lanes in its current effective layout (pattern.layout else song.generator.layout: melody, bass, then active optionals in fixed \
            order sub/drums/reverb, then inactive optionals filling to four); 1 is melody (including melody input and NoMelody), 2 is bass, 3/4 \
            follow that layout. Channel resolution uses the source layout even when overrides.layout is supplied, and a channel-selected lane \
            still freezes its stored cells when inactive. Wrong types (strings like \"3\", floats, booleans), integers outside 1-4, unknown tokens \
            and duplicates after channel-to-lane resolution reject validation_failed naming freeze. Frozen lanes copy complete stored \
            cells (note plus tone/volume/gate, including tracker edits) from the current pattern; frozen timing copies stored per-step \
            speed/meter/step; a frozen melody is the melody input for regenerated sub/reverb and fails like rebuild when no stored melody \
            pitch exists. Other parts regenerate from merged params, effective rows, effective layout and effective seed. overrides.layout sets \
            the result pattern's layout field; otherwise the source pattern's layout field is preserved under the existing effective-layout rule. \
            The result origin stores the effective seed, merged params with the effective layout, effective rows and carried sorted/deduplicated \
            entries; stored chord spans win, else the current generator chord progression's entry 0 spans are stored (a missing progression or \
            generation failure is validation_failed). One undo snapshot on commit, plus dirty, playback stop for the pattern, markers cleared \
            and tracker lanes refreshed; failures mutate nothing. The result always carries warnings (possibly empty), scoped to this pattern \
            only and worded like generate_song's: an empty, single-pitch or sparse (2-3 onsets, at least two pitches) melody lane warns; \
            warnings never fail regeneration.",
        request_example: r#"{"pattern_id": 1, "seed": 42, "overrides": {"melo_density": 4, "bass_row": "final", "layout": {"sub": true, "drums": false, "reverb": false}}, "freeze": [1, "timing"]}"#,
        response_example: r#"{"pattern_id": 1, "name": "Pattern 1", "seed": 42, "keep_seed": false, "warnings": [], "candidate": {"melody_onsets": 6, "melody_pitches": [30, 32, 33, 35], "bass_onsets": 8, "sub_onsets": 5, "drum_onsets": 7, "warnings": []}, "summary": "Regenerated pattern \"Pattern 1\""}"#,
    },
    OperationSpec {
        name: "regenerate_arrangement_slot",
        description: "Regenerate one arrangement occurrence at slot (0-based, inside the current \
            arrangement) using the same seed/keep_seed/dry_run/overrides/freeze payload and validation \
            rules as regenerate_pattern, including the overrides baseline and errors, freeze channel \
            selectors 1-4 resolved from the source pattern's effective display lanes even when \
            overrides.layout is supplied, duplicate/type rejections and seed/keep_seed conflict. \
            Target rule: count the arrangement slots referencing the slot's pattern. count == 1 \
            regenerates the pool pattern in place with the same id and name, unchanged slot reference \
            and pool length, returning cloned: false. count > 1 appends a new concrete pool pattern \
            variant with id max(existing pattern ids)+1 and name \"<source name>*\", records its \
            post-freeze steps/params/layout/chord spans/origin, and repoints only the target slot, \
            leaving the source pattern and other occurrences untouched (cloned: true); frozen lanes \
            and timing copy from the source pattern including tracker edits and controls. Unknown \
            slots, dangling slot pattern ids and invalid payloads reject validation_failed and mutate \
            nothing. Dry-run returns {slot, source_pattern_id, seed, dry_run: true, changed: false, \
            candidate: {melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets, \
            warnings}} with no clone, slot change, snapshot, dirty mark, playback stop, marker \
            change, tracker refresh, summary or chat-history entry; the candidate is computed after \
            freeze with the same four-lane counting rule as regenerate_pattern (pitch or drum key \
            counts, holds and rests do not), and warnings use the prospective clone identity \
            (max id + 1, <source name>*) for a shared source matching commit, while unique-source \
            warnings use the source identity. Commit returns {slot, pattern_id, source_pattern_id, \
            cloned, name, seed, keep_seed, warnings, candidate, summary} — the candidate key echoes \
            the identical candidate object the preview of the same seed promised — with exact \
            summary Regenerated pattern \"<name>\" at arrangement slot <slot> and the effective seed \
            reported and stored in origin. \
            Commit is one atomic document mutation: on success it pushes one undo snapshot, marks \
            dirty, stops affected transport, clears markers and refreshes tracker display lanes; \
            undo/redo restores the pool (removing an appended variant) and the slot reference \
            together. Both regeneration operations are document mutations allowed in apply_ops, \
            participating in upfront parse, shared batch snapshot/rollback and batch summaries.",
        request_example: r#"{"slot": 9, "seed": 42, "overrides": {"bass_row": "final", "layout": {"sub": true, "drums": false, "reverb": false}}, "freeze": [1, "timing"]}"#,
        response_example: r#"{"slot": 9, "pattern_id": 8, "source_pattern_id": 4, "cloned": true, "name": "Am 2*", "seed": 42, "keep_seed": false, "warnings": [], "candidate": {"melody_onsets": 6, "melody_pitches": [30, 32, 33, 35], "bass_onsets": 8, "sub_onsets": 5, "drum_onsets": 7, "warnings": []}, "summary": "Regenerated pattern \"Am 2*\" at arrangement slot 9"}"#,
    },
    OperationSpec {
        name: "rebuild_pattern",
        description: "Keep pattern_id's melody and re-roll its accompaniment from its \
            stored settings at origin seed + 1. One undo snapshot and dirty.",
        request_example: r#"{"pattern_id": 1}"#,
        response_example: r#"{"pattern_id": 1, "name": "Pattern 1", "summary": "Rebuilt pattern \"Pattern 1\""}"#,
    },
    OperationSpec {
        name: "commit_transpose",
        description: "Commit transpose (-5..6): with keep_notes true (the default) \
            shift pitches in place — pattern_id's pattern, or every distinct \
            arrangement pattern when pattern_id is null/absent — refusing \
            atomically when a pitch would leave 0..59. With keep_notes \
            false, or the value already stored, nothing changes. Carve-out: \
            dirty, NO undo snapshot.",
        request_example: r#"{"transpose": 2, "keep_notes": true}"#,
        response_example: r#"{"transpose": 2, "pattern_id": null, "shifted_patterns": 3, "changed": true, "summary": "Set transpose to +2"}"#,
    },
];
