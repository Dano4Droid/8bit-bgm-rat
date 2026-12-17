# 01: API `undo` / `redo` operations over the existing snapshot stacks

**What to build:** Two new HTTPS API operations, `undo` and `redo`, over the shared operation layer, delegating to the existing whole-song snapshot stacks in `src/ui/undo.rs` (bare `Vec<Song>`, cap 100, redo cleared on push). Both take an empty `{}` payload (any JSON object accepted, fields ignored — the `stop_playback`/`get_playback` precedent in `parse_app.rs`) and on success return `{"changed": true, "summary": "Undid last operation"}` / `{"changed": true, "summary": "Redid operation"}`. Where the GUI is silent (empty stack, playback running) the API refuses with `validation_failed` and an explicit message, changing nothing. Successful API undo/redo record no chat-history summary, matching GUI Ctrl+Z/Ctrl+Y. No confirmation flags. Full rationale and pins: [`../spec.md`](../spec.md).

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] `OperationRequest::Undo` / `Redo` (no fields) in `src/ui/operations/requests.rs`
- [ ] Classification `DocumentMutation` + stable names `undo`/`redo` in `request_meta.rs` (document mutation by effect: whole-document restore + dirty)
- [ ] Name-table arms in `request_meta.rs` return exactly `"undo"` / `"redo"`
- [ ] Parse arm(s) accept `{}` via `require_object` and ignore fields, following the `stop_playback` precedent in `parse_app.rs`
- [ ] A non-object body (array/string/number) answers the standard `validation_failed` ("undo requires a JSON object body")
- [ ] Dispatch arms in `execute.rs` route to the new op functions (one shared direction-parameterised helper preferred over two copies)
- [ ] Op functions live with the other document-mutation ops and use `validation_failed` from `support.rs` for every refusal (no new error code)
- [ ] Op guards run *before* any delegation, in the operation layer via `validation_failed` (`support.rs`):
  - empty undo stack → `validation_failed` "nothing to undo", nothing changes
  - empty redo stack → `validation_failed` "nothing to redo", nothing changes
  - `app.is_playing()` → `validation_failed` naming playback, nothing changes — including tracker spans (the GUI methods clear `spans` before their playing check; the API path must not reproduce that)
- [ ] After guards pass, perform the same pop/push + `after_restore` semantics as `App::undo`/`App::redo`: whole-song restore, always dirty (no clean-origin tracking), tracker clamp/close as today; GUI status texts ("Undone"/"Redone") must not substitute for the API result
- [ ] Output variants' `summary()` returns `None`, so `summary_recording.rs` records no chat history despite the DocumentMutation classification
- [ ] Results encoder emits `{"changed": true, "summary": <literal>}` with the pinned literal strings (not via `output.summary()`)
- [ ] Reference entries for `undo` and `redo` (request `{}` example, response example matching the pinned shape) in the family reference file
- [ ] CLI `op` passthrough unchanged — verify no per-operation CLI table needs the new names (existing generic-passthrough tests must stay green untouched)
- [ ] Tests — round-trip: snapshot-producing API mutation (e.g. `regenerate_pattern`), then `undo` restores the prior pattern/document verbatim, then `redo` reapplies it; assert document equality, not just the envelope
- [ ] Tests — multi-step: two mutations, two `undo`s walk back one step at a time to the original document
- [ ] Tests — empty stacks: `undo`/`redo` on empty stacks answer `validation_failed` with the pinned messages and change nothing; second `redo` after an undo+redo pair also fails
- [ ] Tests — playing refusal: with playback running both ops answer `validation_failed` and leave document and tracker state untouched
- [ ] Tests — redo invalidation: mutate, undo, mutate again (snapshot-producing), then `redo` fails with "nothing to redo"
- [ ] Tests — dirty after restore: undoing back to the last-saved document still leaves the song dirty
- [ ] Tests — no chat summary: during an active chat run, API `undo`/`redo` add no entries to memory history or the on-disk sidecar (extend/mirror `undo_and_redo_during_a_run_record_nothing` in `src/ui/app/tests/chat_operation_summaries.rs`)
- [ ] Tests — payload contract: `{}` and `{}`-with-extra-fields accepted; array/string body → `validation_failed`
- [ ] Name-inventory and reference cross-check tests (`src/ui/api/tests/reference.rs`) include `undo` and `redo`; classification case added in `src/ui/operations/tests/`
- [ ] Existing GUI Ctrl+Z/Ctrl+Y tests pass unchanged (status texts, spans-on-refusal behaviour, cap) — this slice adds a surface beside `App::undo`/`App::redo`, it does not reroute or alter them
- [ ] Success result JSON asserted exactly: `{"changed": true, "summary": "Undid last operation"}` / `"Redid operation"`, no extra fields
- [ ] Refusal result JSON asserted: `validation_failed` code, pinned message text, document unchanged
- [ ] Files touched are the standard per-op set only: `requests.rs`, `request_meta.rs`, `execute.rs`, the parse family file, `outputs.rs`, `summaries.rs`, the results family encoder, the reference family file, plus tests — no CLI file, no `undo.rs` change
- [ ] Quality gate passes (`cargo test`, `cargo fmt --check`)

**Verified source facts (do not re-derive):**
- `src/ui/undo.rs`: stacks are bare `Vec<Song>`; `push_undo` caps at `UNDO_CAP = 100` (oldest evicted) and clears redo; `after_restore` always sets `dirty = true`
- GUI empty-stack path sets status "Cannot undo"/"Cannot redo"; GUI playing path clears `tracker.spans` then returns silently — both divergences are pinned in the spec, GUI code stays untouched
- Chat exclusion precedent: `undo_and_redo_during_a_run_record_nothing` in `src/ui/app/tests/chat_operation_summaries.rs` (GUI Ctrl+Z/Ctrl+Y during a run record nothing)
- Recording gate: `summary_recording.rs` captures only DocumentMutation/FileOperation and records only when `output.summary()` is `Some` — hence DocumentMutation + `summary() == None` + literal result summary
- Empty-payload precedent: `stop_playback`/`get_playback` in `src/ui/api/parse_app.rs` via `require_object(...).map(|_| …)`; CLI `op` passthrough is name-generic (no CLI table to extend)
