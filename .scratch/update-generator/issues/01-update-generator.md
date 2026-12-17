# 01: Add update_generator operation

**What to build:** A new `update_generator` library operation that partially updates the song generator parameters in Fresh mode: fields absent from the payload stay unchanged, present fields are validated as a whole, and either the full updated generator block is applied with one undo step or nothing is applied at all. The result returns the full resulting generator block plus `changed` and `summary`, mirroring the preset-update result, so callers can read back the effective parameters after every call.

**Blocked by:** None

**Status:** ready-for-agent

- [ ] Calling `update_generator` with a partial payload changes only the fields present in the payload; absent field = unchanged for every field.
- [ ] A call that changes at least one field returns `changed: true` and a generator block carrying the new value(s) with all absent fields at their prior values.
- [ ] The result is `{generator: <full resulting block>, changed, summary}` with `summary` only meaningful when `changed` is true, mirroring `PresetUpdated`.
- [ ] Empty payload `{}` returns `changed: false`, the full current generator block, and takes no undo snapshot and does not dirty the document.
- [ ] A payload whose every present field equals the current value is likewise `changed: false`, returns the full generator block, and takes no undo snapshot and does not dirty the document.
- [ ] Validate-before-mutate: any field error rejects the whole call, applies nothing (no partial field updates leak through), and the error names the offending field.
- [ ] `preset` is triple-state: absent = keep, `null` = clear, value = set; a set value must exist in the library.
- [ ] Setting `preset` to an existing library id, or clearing it with `null`, is observable in the returned generator block.
- [ ] DIRECTOR DECISION: other fields present in the payload do NOT auto-clear `preset` in this API — explicit payload only, unlike the GUI form's `edited()` behaviour.
- [ ] `seed` accepts any `u64` value.
- [ ] `bars` must be in `1..=256`.
- [ ] `share_identical` must be a bool.
- [ ] `speed` must be in `SONG_SPEEDS` `[360, 312, 276, 240, 216, 192, 168, 156]`.
- [ ] `meter` is a WHOLE object `{num, den}` that must be in `Meter::ALL`; a partial meter object is rejected naming `meter`.
- [ ] `step` must be in `[4, 6, 8, 12, 16, 24, 48]`.
- [ ] `chord`, `bass`, `drums`, `melo_tone`, and `sub_tone` ids must each exist in the library when set.
- [ ] `bass_quantize` must be in `12..=15`.
- [ ] `bass_final_bar` and `drums_final_bar` must each be in `0..=256`.
- [ ] `melo_lowest_note` must be in `28..=33`.
- [ ] `melo_density` must be in `{0, 2, 4}`.
- [ ] `melo_use16` must be a bool.
- [ ] `transpose` must be in `-5..=6`.
- [ ] `layout` is a WHOLE object; only the 6 legal combos are accepted, any other combo is rejected naming `layout`.
- [ ] Every range/list violation above returns `validation_failed` naming the field, with the generator left exactly as it was.
- [ ] On an actual change, exactly one undo snapshot is taken (`push_undo`) before the swap, so one undo restores the prior generator block, and the document is marked dirty.
- [ ] The returned `generator` block always reflects the full resulting parameters after the call, changed or not.
- [ ] The parser lives in `api/parse_generator.rs`, reusing the `optional_*` helpers.
- [ ] The parser reuses the fields triple-state helper (`api/fields.rs:203`) for `preset` and other nullable fields.
- [ ] Validation reuses `validate_params` (`generator_ops.rs`) for the parameter ranges and lists.
- [ ] Validation additionally runs a library existence loop for the `chord`/`bass`/`drums`/`melo_tone`/`sub_tone` (and `preset`) ids, because `validate_params` does not check chord/bass/drums/tone ids.
- [ ] Apply follows the `library_edit_ops` precedent: clone the current generator, set the present fields on the clone, compare for `changed`, take one `push_undo`, then swap.
- [ ] The operation is Fresh-only: no session/GUI variant is added.
- [ ] Implementation plumbing mirrors the other library operations: variant in `operations/requests.rs`.
- [ ] `request_meta.rs` classifies the variant as `DocumentMutation` with the operation name `update_generator`.
- [ ] `execute.rs` dispatches the variant to the generator apply function.
- [ ] `outputs.rs` gains the new output type carrying `{generator, changed, summary}`.
- [ ] `summaries.rs` produces the summary, meaningful only when `changed` is true.
- [ ] `api/reference_library.rs` gains the `OperationSpec` so the generated operation reference documents `update_generator`.
- [ ] `api/results_library.rs` gains the result encoder returning the full generator block.
- [ ] CLI passthrough is unchanged: the operation flows through the existing generic CLI/API dispatch with no CLI changes.
- [ ] Tests in `operations/tests/library_generator.rs` cover: partial update changes only present fields with one undo step; undo restores the prior generator block.
- [ ] Tests in `operations/tests/library_generator.rs` cover: `{}` and all-identical payloads are `changed: false` no-ops with no snapshot and no dirty; a mid-payload field error applies nothing.
- [ ] Tests in `api/tests/library_generator.rs` cover: preset triple-state (absent keeps, `null` clears, value sets and must exist); other fields present do not auto-clear `preset`.
- [ ] Tests in `api/tests/library_generator.rs` cover: unknown chord/bass/drums/tone ids rejected naming the field; whole-object `meter`/`layout` rules; each numeric/list field range enforced naming the field.
- [ ] Tests in `api/tests/reference.rs` name inventories include `update_generator` in the operation-name inventory.
