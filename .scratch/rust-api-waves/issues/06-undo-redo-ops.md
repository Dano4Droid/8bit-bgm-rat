# 06: API `undo`/`redo` operations and skill patch

**What to build:** An agent can take back its own last change — or reapply it — through the API, making regeneration and editing experiments reversible like GUI Ctrl+Z/Ctrl+Y, with refusals that say so explicitly instead of silently succeeding.

**Blocked by:** 05 (Partial generator update (`update_generator`) and skill patch)

**Status:** ready-for-agent

- [ ] New `undo`/`redo` operations (App family) accept the uniform empty-object payload (object required, fields ignored, mirroring the playback precedents); success results are exactly `{"changed": true, "summary": "Undid last operation"}` / `{"changed": true, "summary": "Redid operation"}`
- [ ] Empty undo/redo stack → `validation_failed` ("nothing to undo" / "nothing to redo"); playback running → `validation_failed` naming playback; both refusals change nothing at all
- [ ] Guards run in the operation layer before delegating to the GUI undo/redo methods, in a new small undo-operations module — a refused API call has zero side effects (including tracker spans, which the GUI path clears before its checks); GUI methods unchanged
- [ ] Successful undo/redo inherit existing restore semantics exactly: whole-song restore, always dirty (no clean-origin tracking), redo cleared by the next snapshot-producing mutation, snapshot cap unchanged; no labels exist, so summaries stay generic (label stack explicitly future work)
- [ ] Classification is DocumentMutation with a `None` output summary (result summaries are encoder literals), so API undo/redo record no chat-history entry — extending the GUI exclusion; no confirmation flag
- [ ] Generated operation reference gains both ops with the pinned request/response examples and refusal descriptions; CLI passthrough unchanged (no CLI table to extend)
- [ ] Skill: regeneration/audit guidance drops the "no API undo" caveat and states undo availability plus its empty-stack/playing refusals
- [ ] Tests: round-trip (mutation → undo restores verbatim → redo reapplies, document equality asserted); multi-step walk; empty-stack refusals incl. second redo; playing refusal leaves document and tracker untouched; redo invalidation after new mutation; dirty after restore; no chat summary recorded during a run (memory + sidecar); payload contract (`{}`/extra fields ok, non-object refused); inventories include both ops; existing GUI undo/redo tests pass unchanged
- [ ] `cargo test` and `cargo fmt --check` pass
