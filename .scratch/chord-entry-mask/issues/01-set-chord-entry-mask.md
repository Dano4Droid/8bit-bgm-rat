# 01: Add set_chord_entry_mask operation

**What to build:** A new `set_chord_entry_mask` library operation that replaces one chord-progression entry's 12-cell notes mask (`0`/`1`/`2`/`3`/`9` per cell) in Fresh mode, mirroring the existing chord-entry role operation's locking, validation order, undo, and result conventions, so an agent or API caller can retune an entry's harmony without a GUI edit. The payload carries no base field; an explicit entry base that the new mask cannot fit is a refusal, never a silent rewrite.

**Blocked by:** None

**Status:** ready-for-agent

- [ ] Calling `set_chord_entry_mask` with payload `{"id": <chord-progression-id>, "index": <entry-index>, "notes": "<12-digit mask>"}` sets entry `index` of progression `id` to the given mask, observable in the saved library state.
- [ ] The mask field is named `notes`, mirroring `set_chord_span`, and is the only mask-carrying field in the payload.
- [ ] The result is `{changed, summary}`; `summary` names the updated entry (progression and entry index) when `changed` is true.
- [ ] A valid call on an unlocked pool with a different mask succeeds end-to-end and returns `changed: true`.
- [ ] CLI passthrough needs no change: the operation flows through the existing generic CLI/API dispatch unchanged.
- [ ] The generated operation reference gains the `set_chord_entry_mask` op, with its payload fields and result documented from the operation's `OperationSpec`.
- [ ] On a non-empty chord pool, the call refuses first via `refuse_chords_locked` (`src/ui/operations/library_ops.rs:40`), returning the same locked-pool refusal as the existing role op.
- [ ] That pool-non-empty refusal happens before any id, index, or mask validation, in the same order as the existing role op; a locked pool masks even a malformed payload's later validation errors.
- [ ] Mask parsing uses `ChordMask::parse`: exactly 12 cells, each digit one of `0`, `1`, `2`, `3`, `9`.
- [ ] A mask that fails `ChordMask::parse` (wrong length or illegal digit) returns parse-layer `validation_failed` and changes nothing.
- [ ] Library-layer validation requires at least one Required/Tone cell (`has_required_or_tone`, `src/model/chord.rs:107`); a mask with none is rejected with `MaskWithoutRequiredTone` as `validation_failed` and changes nothing.
- [ ] There is explicitly NO root-required rule: a mask is not rejected for lacking any particular scale degree.
- [ ] Multi-root masks are legal and applied as given, provided they pass parse and the `has_required_or_tone` check.
- [ ] A repeat entry (notes absent) is refused with `validation_failed` `"entry {index} has no notes mask"`, mirroring `apply_role`'s repeat-entry refusal, and changes nothing.
- [ ] DIRECTOR DECISION — base policy: the payload carries no base, so callers cannot set, clear, or rewrite an entry's base through this operation.
- [ ] DIRECTOR DECISION — base policy: if the entry has an explicit base and the new mask does not satisfy `mask.base_fits(base)`, the call rejects with `validation_failed` and changes nothing.
- [ ] That base rejection performs no silent clear or rewrite of the base; the entry keeps its prior mask and explicit base exactly.
- [ ] Rationale: rejecting preserves the entry's explicit base rather than silently changing harmony the caller did not ask to change.
- [ ] If the entry has no explicit base, a mask that passes parse and library validation is applied without any base-fit check.
- [ ] Submitting a mask identical to the entry's current mask returns `changed: false` and leaves the entry untouched.
- [ ] An identical-mask call still returns the full `{changed, summary}` result, with `changed: false`.
- [ ] The identical-mask case takes no undo snapshot and does not dirty the document (Fresh-mode early return precedent in `apply_role`).
- [ ] On an actual change, exactly one undo snapshot is taken before the mutation, so one undo restores the prior mask.
- [ ] On an actual change the document is marked dirty, and `summary` names the updated entry.
- [ ] After a changed call, reading the progression shows the new mask at `index`, and every other entry in that progression is unchanged.
- [ ] After a changed call, other progressions are unchanged, and no other property of the updated entry is altered by this call.
- [ ] Undoing the one snapshot from a changed call restores the prior mask at `index`.
- [ ] An unknown progression `id` or out-of-range `index` returns `validation_failed` and changes nothing, after the pool-non-empty refusal.
- [ ] Every failure stage — locked pool, unknown id/index, repeat entry, parse failure, `MaskWithoutRequiredTone`, base-fit rejection — leaves the library exactly as it was before the call.
- [ ] Implementation mirrors `SetChordEntryRole`: add the operation variant in `operations/requests.rs`.
- [ ] `request_meta.rs` classifies the variant as `DocumentMutation` with the operation name `set_chord_entry_mask`.
- [ ] `execute.rs` dispatches the variant to the chord-ops apply function.
- [ ] `chord_ops.rs` gains the apply function, reusing the existing lock/entry-lookup helpers rather than duplicating them.
- [ ] `outputs.rs` gains the new output type carrying `{changed, summary}`.
- [ ] `summaries.rs` produces the summary naming the updated entry.
- [ ] `api/parse_library.rs` gains the parse branch, reusing `fields::chord_mask` for the `"notes"` field.
- [ ] `api/reference_library.rs` gains the `OperationSpec` for the generated operation reference.
- [ ] `api/results_library.rs` gains the result encoder for the new output.
- [ ] Tests in `operations/tests/library_generator.rs` cover: mask applied with one undo snapshot and dirty state; undo restores the prior mask.
- [ ] Tests in `operations/tests/library_generator.rs` cover: identical mask is a no-op with `changed: false`; repeat entry refused; explicit-base mismatch refused unchanged; locked pool refuses first.
- [ ] Tests in `api/tests/library_generator.rs` cover: parse-layer `validation_failed` for malformed masks; `MaskWithoutRequiredTone` rejection.
- [ ] Tests in `api/tests/library_generator.rs` cover: multi-root mask accepted; `{changed, summary}` result shape on both changed and identical-mask calls.
- [ ] Tests in `api/tests/reference.rs` name inventories include `set_chord_entry_mask` in the operation-name inventory.
- [ ] No GUI variant is added; the operation is Fresh-mode API/library only, like the role op it mirrors.
