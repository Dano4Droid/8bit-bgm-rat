# 05: Regeneration overlay: arrangement-slot target

**What to build:** Extend the Regeneration overlay to arrangement-slot targets on the Song tab (`r` or Regenerate action button under arrangement focus). The overlay captures the target slot and its source pattern id at open, shows title `Regeneration — slot {slot} ({name})`, and previews/commits through the existing arrangement-slot regeneration operation with the same full-parity form/result behavior as ticket 04. Unique-reference slots regenerate in place; shared-source slots clone a new `<source name>*` variant at max id + 1 and repoint only that slot. After commit, arrangement selection stays on that slot and pool selection moves to the new clone id only when cloned. If undo/redo or another document change removes the target pattern or changes the slot's pattern while the overlay is open, preview/commit fails inline and changes nothing. Close discards form values (Song overlay is fresh each time).

**Blocked by:** 04 — Regeneration overlay: pool pattern target

**Status:** done

- [x] Song tab arrangement focus `r` and the Regenerate action button open the overlay with title `Regeneration — slot {slot} ({name})`; keyboard/row/action behavior matches ticket 04; `Esc`/Close returns with no song side effects.
- [x] Preview dry-run displays the candidate result block with no snapshot/dirty/playback change and does not replace retained generation warnings.
- [x] Commit on a unique-reference slot regenerates in place, leaves the pool unchanged, takes one snapshot/marks dirty/stops playback per existing operation, and keeps arrangement selection on that slot.
- [x] Commit on a shared-source slot clones `<source name>*` at max id + 1, repoints only that slot, leaves source/other slots untouched, keeps arrangement selection on the slot, and selects the new clone in the pool; result block shows committed summary plus candidate stats/warnings.
- [x] Stale-target protection: after undo/redo or another change removes the target pattern or puts a different pattern in that slot, preview/commit shows inline validation error and changes nothing.
- [x] Closing the overlay discards form values (Song-tab overlays always start from defaults); tests cover slot title, clone/in-place selection, stale target, snapshot/dirty/playback, and empty/error paths through the existing GUI and operation seams.
- [x] Help, README, and ADR 0001 are updated to record the new R9 GUI surface while noting no format/API persistence change.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.

## Answer

Implemented the Song-tab arrangement-slot target end to end on top of ticket 04's shared form/state/render surface.

- `RegenerationTarget` gained an `ArrangementSlot { slot, pattern_id, name }` variant captured at open; its title is `Regeneration — slot {slot} ({name})`. `r` and the arrangement `Regenerate` action button open it for the focused slot.
- Preview and commit route the same form configuration through `RegenerateArrangementSlot`. Preview renders the shared candidate block with no document/snapshot/dirty/playback effects and never replaces retained generation warnings.
- Unique-reference slots commit in place; shared sources append the operation's `<source name>*` clone at max id + 1, leaving source/other slots untouched. Arrangement selection stays on the slot and pool selection moves to the clone only when cloned; after a clone commit the open overlay advances its captured target to that clone so further actions stay usable.
- Slot targets are validated against the captured source id before both actions: a removed slot/pattern or a slot now holding another pattern produces an inline error with no snapshot, dirty mark or playback stop.
- Closing and reopening starts from a fresh default form (Song overlays retain nothing).
- Help, README and ADR 0001 describe the slot surface, in-place/clone selection, stale refusal and the unchanged v1 format/API/CLI persistence contract.
- Tests cover slot title/open from key and button, fresh close/reopen, preview side-effect freedom, unique in-place commit, shared clone/repoint/selection, stale targets after replacement/removal/undo and missing patterns, plus empty arrangement. Shared fixtures were moved to `regeneration_slot_support.rs`; generation-based test fixtures now pin seed 42 so warning-sensitive tests are deterministic.

Commits: `1f86146` feat(regeneration): add arrangement-slot regeneration overlay; `cc4f140` test(regeneration): cover arrangement-slot overlay behavior; `78c67fd` fix(regeneration): address review findings on slot overlay; `69404fa` style(help): drop trailing blank line after topic split.

Checks (after the last code/docs edit):
- `cargo fmt --check` — exit 0, no output.
- `cargo test` — lib `1200 passed; 0 failed; 3 ignored`; end-to-end `2 passed; 0 failed`; doc-tests 0 passed.
- `python -B -m unittest discover -s docs/api/tests -t docs/api/tests` — `Ran 90 tests ... OK`.

Code review (parallel read-only reviewers over `000ecc9...HEAD`):
- Standards verdict: correct; no hard correctness or cross-boundary defects. Findings fixed: duplicated `r`/button focus switch (delegated to the shared command), redundant candidate rebinds, private `open_slot`, unconditional empty-path button assertion, test-file size/helper duplication (fixtures split into a support module), and over-ceiling help module (Regeneration/Dialogs/Mouse topics split into focused modules).
- Spec verdict: implemented and matching on title, entry points, preview/commit, in-place vs clone selection, stale refusal, close semantics and docs; no ticket 06 scope creep. Follow-ups fixed: README now states no format/API persistence change, empty-path test is unconditional, the clone commit retargets the open overlay so it does not immediately go stale, and the stale Help topic comment was replaced by the split module header.

Residual risk: none known. Only the ticket 05 tracker file was committed among tracker files; ticket 01's working-tree edits, ticket 06, the spec, and `.scratch/8bit-bgm-rat/tmp/` were left untouched.
