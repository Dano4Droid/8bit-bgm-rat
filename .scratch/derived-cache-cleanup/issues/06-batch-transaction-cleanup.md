# 06: Leaner batch transaction

**What to build:** Batch apply keeps its isolated full-app transaction model but removes the redundant data copies. Transaction app construction moves into a single host-owned constructor over the live app and transaction song; the pre-batch baseline clone is deleted by comparing the transaction song against the still-untouched live song before commit; and the built-in library is shared through a reference-counted handle instead of deep-cloned. The transaction still holds one isolated song copy, and all batch-visible semantics stay unchanged.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Transaction app construction has one host-owned constructor. Fields operations may read (workspace directory, filename, playback-position mirror, input octave, generator-form snapshot for preset creation) are mirrored; view/history/API/chat/transport state stays inert. Adding an app field leaves one transaction construction site to update.
- [x] The pre-batch baseline clone is removed; changed-batch detection compares the transaction song with the untouched live song before commit. The transaction still copies the live song once for rollback isolation, and the built-in library is shared by reference-counted handle rather than deep-cloned.
- [x] Batch invariants are preserved: any entry error discards the transaction untouched; a changed batch pushes exactly one undo snapshot, installs the song, sets one dirty mark, syncs audio library/looping, replays per-output follow-ups in entry order, stops any running Song/Tracker transport regardless of which entry changed the document, clears markers, refreshes tracker lanes, repairs stale pool/arrangement selections, and resets Song cursors/scrolls for generation; latest-generation warnings replay in entry order on both changed and unchanged batches; an unchanged batch takes no snapshot.
- [x] Existing batch tests for rollback, single snapshot/dirty mark, follow-up order, sync, selection repair, transport stop, and latest-warning replay remain green. Any added test asserts observable behavior (for example a transaction reads the live built-in library, and a failing batch leaves the live song untouched), not copy counts or sharing internals.
- [x] No narrow operation-context replacement for the full app is introduced; operation signatures stay as they are.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.
