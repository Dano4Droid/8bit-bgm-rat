Status: ready-for-agent

# API Undo and Redo Operations

## Problem Statement

The GUI has long had Ctrl+Z / Ctrl+Y undo and redo over whole-song snapshots (`src/ui/undo.rs`), but the HTTPS
operation API exposes no way to step backwards or forwards through them. An agent driving the app through the
API can mutate a song (regenerate, edit, generate) yet cannot take back its last change: it must either leave
the bad edit in place or ask the human to undo it by hand. That breaks the API's promise that API callers work
through the same operation layer with the same semantics as GUI handlers.

Two properties of the existing GUI behaviour make a naive passthrough wrong. First, the GUI is silent where an
API must be explicit: undo on an empty stack only sets a transient "Cannot undo" status, and undo/redo during
playback return with no status at all. An API caller that gets a success envelope for a no-op cannot tell
whether anything was undone. Second, the existing chat-summary recording deliberately excludes undo/redo
(pinned by `undo_and_redo_during_a_run_record_nothing` in `src/ui/app/tests/chat_operation_summaries.rs`): an
API undo that recorded a summary would pollute the bound song's chat history with an entry the GUI path never
writes.

## Solution

Add two operations, `undo` and `redo`, to the shared operation layer and the HTTPS API, with the same
empty-payload contract as the other empty-payload operations (`stop_playback`, `get_playback`, … in
`src/ui/api/parse_app.rs`): the request body must be a JSON object (`{}`), and any fields in it are ignored.
On success each returns `{"changed": true, "summary": "Undid last operation"}` or
`{"changed": true, "summary": "Redid operation"}`. On refusal each answers `validation_failed` with an
explicit message — never a silent success.

The operations delegate to the existing `App::undo` / `App::redo` snapshot machinery, so all restore semantics
(whole-song replacement, tracker clamp/close, always-dirty) are inherited unchanged. The operation layer adds
the guards the GUI omits: it checks the stack and the transport first and refuses with `validation_failed`
instead of relying on the GUI's status strings. Successful API undo/redo record no chat-history summary,
matching the pinned GUI behaviour.

There are no CLI changes: the generic `op <name>` passthrough forwards any operation name without a
per-operation table, so `undo`/`redo` work through it unchanged once they exist in the dispatch.

## User Stories

1. As an agent, I want to call `undo` after a mutation I made (e.g. `regenerate_pattern`), so that I can take back my own bad edit without involving the human.
2. As an agent, I want `undo` to restore the exact prior document, so that the song returns to the state before my last snapshot-producing operation.
3. As an agent, I want to call `redo` after an `undo`, so that I can reapply the edit I just took back if I change my mind.
4. As an agent, I want `undo` on an empty undo stack to answer `validation_failed` ("nothing to undo"), so that I can distinguish "undone" from "nothing happened" instead of misreading a silent no-op as success.
5. As an agent, I want `redo` on an empty redo stack to answer `validation_failed` ("nothing to redo"), for the same explicitness.
6. As an agent, I want `undo`/`redo` while playback is running to answer `validation_failed`, so that I learn the call was refused rather than believing the document changed under playing audio.
7. As an agent, I want an undo/redo result of `{"changed": true, "summary": "Undid last operation"}` / `"Redid operation"`, so that the envelope states plainly what happened.
8. As an agent, I want undo/redo to leave no entry in the bound song's chat history, so that the shared conversation transcript is not polluted with meta-entries the human's Ctrl+Z never writes.
9. As a composer, I want API undo/redo to behave exactly like GUI Ctrl+Z / Ctrl+Y (same snapshots, same dirty flag, same tracker refresh), so that the two surfaces never diverge.
10. As a composer, I want a restored document to be marked dirty even when it matches the last saved file, so that saving behaviour after undo matches today's GUI behaviour (no clean-origin tracking is added).
11. As a composer, I want a new mutation after an undo to clear the redo stack exactly as today, so that `redo` after a fresh edit correctly reports nothing to redo.
12. As a developer, I want `undo`/`redo` plumbed exactly like every other operation (request, classification, name, parse, execute, output, summary, result encoding, reference, inventories), so that the operation-reference cross-checks cover them with no special cases.
13. As an agent, I want `undo` with a `{}` body — and only a JSON object body — to be accepted like `stop_playback`, so that the empty-payload contract is uniform across the API.
14. As an agent, I want repeated `undo` calls to walk back multiple snapshot-producing operations one at a time, so that I can unwind a whole sequence of my edits.
15. As an agent, I want `redo` immediately after a successful `undo` to succeed, and a second `redo` with nothing left to reapply to fail explicitly, so that stack exhaustion is always visible.
16. As a composer, I want undo/redo to need no confirmation flag, so that taking back an edit is as frictionless through the API as Ctrl+Z is in the GUI (the step is itself reversible via `redo`).
17. As a composer, I want API undo to leave the chat binding and session untouched (no sidecar rebinding, no history entry), so that undoing through the API cannot disturb the conversation the way a file operation could.
18. As a developer, I want the playing/empty-stack guards in the operation layer rather than inside `App::undo`, so that GUI behaviour (silent refusal, status texts, spans clearing) is unchanged for the human surface.

## Implementation Decisions

- **Operation shape.** New `OperationRequest::Undo` and `OperationRequest::Redo` variants with no fields; new output variants for the two successes. API names are exactly `undo` and `redo`. Request payload is `{}`: the parse layer accepts any JSON object via the existing `require_object` helper (`src/ui/api/fields.rs`) and ignores its fields, identical to `stop_playback` / `get_playback` in `parse_app.rs` (`.map(|_| OperationRequest::…)`). A non-object body is the usual `validation_failed` ("undo requires a JSON object body").
- **Result shape.** On success the result JSON is `{"changed": true, "summary": "Undid last operation"}` for undo and `{"changed": true, "summary": "Redid operation"}` for redo. The `summary` string is emitted by the results encoder as a literal for these outputs, not via `OperationOutput::summary()` (see the summary decision below).
- **Empty-stack refusal.** If the relevant stack is empty, the operation fails with `validation_failed` — message exactly `nothing to undo` / `nothing to redo` — and changes nothing. This deliberately diverges from the GUI, where an empty stack only sets the transient status "Cannot undo" / "Cannot redo" (`src/ui/undo.rs`): an API success envelope for a no-op would be a lie, so the API must be explicit where the GUI is silent.
- **Playing refusal.** If `app.is_playing()` is true, both operations fail with `validation_failed` (message naming playback) and change nothing. This mirrors `App::undo`/`App::redo` in `undo.rs`, which return without restoring while playing — but note their exact current behaviour: they clear `tracker.spans` *before* the playing check and then return silently with no status text. The API operations must not reproduce that partial side effect: the guard runs in the operation layer before any delegation, so a refused API call leaves the app completely untouched (spans included). The GUI methods themselves are unchanged.
- **Restore semantics inherited.** A successful undo/redo runs the existing snapshot restore: the whole `Song` (embedded libraries included) is replaced, `after_restore` marks the song dirty unconditionally (`dirty = true`, no clean-origin tracking in v1), clears `export_summary`/`step_view`, repoints audio at the restored libraries, and clamps or closes the tracker as today. Selection/range state is not restored, as today. Delegation must not re-implement any of this; the operation performs the same stack pop/push `App::undo`/`App::redo` perform, or calls them after its own guards pass (taking care that the GUI methods' status texts — "Undone"/"Redone" — do not leak into or substitute for the API result).
- **Redo invalidation pinned.** Pushing a new snapshot clears the redo stack (`push_undo` in `undo.rs` clears `redo`), so any new snapshot-producing mutation after an undo makes a subsequent `redo` fail with `nothing to redo`. This is existing behaviour, unchanged; the API inherits it for free and a test pins it.
- **Classification: DocumentMutation, summary None.** `Undo`/`Redo` classify as `OperationClass::DocumentMutation` in `request_meta.rs`: they replace the entire document and mark it dirty, which is a document mutation by effect, not read or app-state behaviour. However, their outputs' `summary()` returns `None`. Classification alone does not record history — `summary_recording.rs` captures a snapshot only for DocumentMutation/FileOperation *and* records only when the output summarises (`OperationOutput::summary` is `Some`) — so API undo/redo record no chat-history entry, exactly like GUI undo/redo. This extends the pinned behaviour of `undo_and_redo_during_a_run_record_nothing` (`chat_operation_summaries.rs`), which covers GUI Ctrl+Z/Ctrl+Y during a run; the new API path must satisfy the same property. The result-JSON `summary` field is therefore a literal in the encoder, decoupled from `summary()`.
- **No confirmation, no session interaction.** Undo/redo take no `ConfirmFlags`: they are reversible (redo/undo again) and the GUI asks for no confirmation either. They are not file operations — they never rebind, move, or reset the chat sidecar or session state; `summary_recording.rs`'s rebinding branches (Open/New/SaveAs) do not apply. The only session-visible effect is the document replacement itself.
- **What undo undoes.** Undo steps back over the last *snapshot-producing* operation. Most document mutations push exactly one snapshot via `App::push_undo`; carve-outs exist that take no snapshot (e.g. the generator keep-notes transpose commit in `generator_ops.rs`: dirty, no snapshot) — for those, undo steps over them to the last snapshot. The concept is pinned here and inventoried in Further Notes; no exhaustive audit of snapshot producers is required by this slice, and no new carve-outs are created.
- **Generic summaries in v1.** The snapshot stacks in `undo.rs` are bare `Vec<Song>` with no labels, so the only honest summary is the generic pinned string. Adding a label stack beside the snapshots (so undo could say what it undid) is explicitly out of scope and a possible future slice.
- **Plumbing.** Like every other operation, in this order: `OperationRequest` variant (`src/ui/operations/requests.rs`); classification + stable name (`request_meta.rs`); dispatch arm (`execute.rs`); parse arm accepting `{}` (`src/ui/api/parse.rs` family chain — place with the family the implementer extends, following the `parse_app.rs` empty-payload precedent); output variant (`src/ui/operations/outputs.rs` or its family file); `summary()` returning `None` (`summaries.rs`); result JSON with literal summary (`src/ui/api/results.rs` family encoder); reference entries with request/response examples (`reference_app.rs` or the extended family file); name-inventory and reference cross-check tests updated in `src/ui/api/tests/reference.rs` plus the classification case in `src/ui/operations/tests/`. The op functions use `validation_failed` from `support.rs` for refusals. Symmetric implementation: one shared helper parameterised by direction is preferred over two near-identical functions.

- **Reference examples (pinned).** `undo` request example `{}`; response example `{"changed": true, "summary": "Undid last operation"}`. `redo` likewise with `"Redid operation"`. Descriptions state the empty-stack and playing refusals in prose, so the generated reference is self-sufficient for an agent that reads only it.
- **Error envelope.** Refusals use the standard structured error path (`validation_failed` code via `OperationError`), identical in shape to other refused mutations — no new error code is invented for undo/redo.
- **Depth and cost inherited.** Undo depth stays capped by `UNDO_CAP` (100) with oldest-first eviction; nothing in this slice raises, lowers, or exposes the cap. Each successful undo/redo is O(whole-song clone) exactly as the GUI path is today.
- **GUI keys unchanged.** Ctrl+Z / Ctrl+Y continue to call `App::undo`/`App::redo` directly and keep their status strings ("Undone"/"Redone"/"Cannot undo"/"Cannot redo"); this slice adds the operation-layer entry points beside them, it does not reroute the keys through the API-result shapes.

## Testing Decisions

- Assert observable behaviour at the existing seams: the API/app test architecture (`execute_from_api` / API request helpers) and `App` state (`song`, dirty flag, undo/redo stacks). No new test architecture, no source-text assertions.
- **Undo/redo round-trip:** perform a snapshot-producing API mutation (e.g. `regenerate_pattern` or a metadata set), then `undo` restores the prior pattern/document verbatim, then `redo` reapplies it. Assert document equality at both steps, not just the result envelope.
- **Multi-step walk:** two snapshot-producing mutations, then two `undo`s return to the original document one step at a time.
- **Empty stacks:** `undo` with an empty undo stack and `redo` with an empty redo stack each answer `validation_failed` with the pinned messages (`nothing to undo` / `nothing to redo`) and leave the document unchanged. A second `redo` after a successful undo+redo pair also fails this way.
- **Playing refusal:** with playback running, `undo` and `redo` answer `validation_failed` and leave the document — and tracker selection state — untouched.
- **Redo invalidation:** mutate, undo, mutate again (snapshot-producing), then `redo` fails with `nothing to redo`.
- **Dirty after restore:** undoing back to the last-saved document still leaves `dirty == true` (existing `after_restore` semantics, no clean check).
- **No chat summary:** during an active chat run bound to the song, API `undo` and `redo` add no history entries — extend or mirror `undo_and_redo_during_a_run_record_nothing` in `chat_operation_summaries.rs` for the API path, asserting both memory history and the on-disk sidecar.
- **Payload contract:** `{}` accepted; a non-object body (array/string) answers `validation_failed`; extra fields in the object are ignored, matching `stop_playback`.
- **Inventories:** the operation-name inventory and reference cross-check tests in `src/ui/api/tests/reference.rs` (and classification case in `operations/tests/`) include `undo` and `redo`; the request example parses and the response example matches the pinned result shape exactly.
- **Result-envelope assertions:** success results carry exactly `changed: true` plus the pinned `summary` literal — no extra fields — and refusal results carry the `validation_failed` code with the pinned message as the error text.
- **No-regression:** existing GUI undo/redo tests (status texts, spans behaviour, stack cap) pass unchanged; this slice adds a surface, it does not move the existing one.

## Out of Scope

- Labelled snapshots: no label stack beside `Vec<Song>`, no per-operation undo descriptions, no `summary` naming what was undone. Generic summaries only.
- Clean-origin tracking: restored documents are always dirty, as today; detecting "back at the saved state" is not added.
- Undo/redo history browsing, multi-step counts (`undo n`), or selective undo.
- Changing GUI Ctrl+Z/Ctrl+Y behaviour, its status texts, or its recording exclusion.
- Any change to the GUI methods' spans-clearing order: the GUI keeps clearing spans even when refusing during playback; only the API guard avoids the side effect.
- Any audit or change of which existing operations push snapshots (the transpose carve-out and friends stay as they are).
- Confirmation flags or dialogs for undo/redo.

## Further Notes

- This spec follows the house structure of `.scratch/tempo-per-pattern/spec.md`; the companion ticket is `issues/01-undo-redo-ops.md` in this directory.

- **Snapshot producers (concept + partial inventory).** A snapshot producer is any operation that calls `App::push_undo` before mutating. Known families: document edits (`doc_ops.rs`), context/arrangement ops, step/timing ops, library/chord ops, generator ops (generate/regenerate/rebuild — one snapshot each), and the Song-page BPM cycle. Known non-producers (undo steps over them): the keep-notes transpose commit (`generator_ops.rs`, dirty with no snapshot), play-range and looping settings, and copy/transpose/selection changes per the `push_undo` doc comment in `undo.rs`. This list is illustrative, not exhaustive; the invariant this slice pins is only that undo goes to the last snapshot that exists.
- **Verified against source:** stacks are bare `Vec<Song>` capped at `UNDO_CAP = 100` with redo cleared on push; empty-stack GUI path sets "Cannot undo"/"Cannot redo"; playing GUI path clears `tracker.spans` then returns silently; `after_restore` always sets `dirty = true`. The API divergences (explicit `validation_failed`, no partial side effect, literal result summary with `summary() == None`, DocumentMutation classification) are deliberate and confined to the operation layer.
- A future slice could add a parallel label stack pushed alongside snapshots; until then the generic summary strings are the contract.
- Implementation order suggestion (single ticket, no slicing needed): request/classification/name first (inventory tests go red), then parse + dispatch + op guards, then output/summary/encoder, then reference, then the behaviour tests — the ticket's checklist is already in that order.
