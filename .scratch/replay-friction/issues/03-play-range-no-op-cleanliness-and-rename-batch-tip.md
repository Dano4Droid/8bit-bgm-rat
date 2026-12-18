Status: resolved

# 03: No-op play-range writes leave the song clean + batch-rename skill tip

**What to build:** Setting the play range to what it already is no longer
marks the song dirty. `set_play_range` and `reset_play_range` mark the song
dirty (and clear the status line and export summary) only when the resulting
range actually differs; a no-op call answers the same `changed: false` result
JSON as today (with summary suppressed as today) but leaves the dirty flag,
status line and export summary untouched. This aligns the two play-range
operations with every other document mutation's no-op semantics.

Everything else about these operations is preserved exactly: no undo
snapshot in either case (the existing carve-out stays), a changed range
still takes the `Set play range a-b` summary, marks dirty, clears the export
summary and stops playback. The manual GUI reset path keeps its own
behavior; only the operation API's two play-range operations align. Inside
`apply_ops` batches the standalone no-op alignment holds, so the existing
all-no-op-batch guarantee (no snapshot, dirty flag untouched) is preserved
for play-range entries too.

Two tests pin the removed behavior and get updated to the new contract
rather than re-pinned: the API-level carve-out test
(`play_range_and_bpm_keep_their_undo_carveouts_over_the_api` — its
changed-call assertions stay valid) and the operation-level no-op test
asserting a same-handle set marks the song dirty.

Docs land in this ticket: the two play-range operation-reference entries
drop the "marks the song dirty whether or not the range moved" carve-out
wording and state the new no-op cleanliness; the skill gains one paragraph
(in its batched-edits section or arrangement recipes, whichever fits the
flow) teaching that a run of pattern renames — the eight renames ending the
acceptance replay is the example — is a textbook `apply_ops` use: one batch,
one snapshot, one dirty mark, one history summary, versus one each
standalone.

**Blocked by:** 02 (linear chain for one-executor-at-a-time simplicity; the
files are largely disjoint from 02 apart from the skill).

- [x] A no-op `set_play_range` answers `changed: false` with the song not dirty, status line and export summary untouched, no snapshot, playback not stopped — `setting_the_play_range_clamps_handles_and_marks_dirty_only_on_change_without_a_snapshot` (same-handle no-op) and `no_op_play_range_set_and_reset_leave_the_song_clean_and_playing` (running transport stays playing); API `play_range_and_bpm_keep_their_undo_carveouts_over_the_api`
- [x] A no-op `reset_play_range` (already-full range) likewise leaves the song clean — `no_op_play_range_set_and_reset_leave_the_song_clean_and_playing` (clean dirty flag, status and export summary preserved, no snapshot, playback still playing); API same-name test
- [x] A changed play range keeps today's behavior: `Set play range a-b` summary, dirty mark, export-summary clear, playback stop, and still no undo snapshot — `setting_the_play_range_clamps_handles_and_marks_dirty_only_on_change_without_a_snapshot`, `resetting_the_play_range_restores_the_whole_arrangement`, `a_changed_play_range_stops_a_running_song_transport`; `manual_gui_reset_keeps_its_dirty_no_op_behavior` preserves the manual GUI reset path
- [x] The two pinning tests are updated to the new contract: the API carve-out test and the operation-level no-op dirty assertion — `play_range_and_bpm_keep_their_undo_carveouts_over_the_api` keeps its changed-call assertions and adds clean no-op set/reset checks; `setting_the_play_range_clamps_handles_and_marks_dirty_only_on_change_without_a_snapshot` now asserts the no-op leaves the song clean instead of dirty
- [x] A batch containing a no-op play-range entry keeps the all-no-op-batch guarantee (no snapshot, dirty flag untouched) — operation seam `a_batch_with_only_no_op_play_range_entries_leaves_the_live_app_untouched` and wire `unchanged_batch_takes_no_snapshot_and_keeps_dirty_clear`
- [x] The two play-range operation-reference entries state no-op cleanliness instead of the dirty-carve-out wording; reference cross-check tests stay green — `src/ui/api/reference.rs` `set_play_range` and `reset_play_range` descriptions now state changed-range behavior and that a no-op answers `changed: false` with no summary and leaves dirty flag/status line/export summary untouched, no undo snapshot in either case; `cargo test reference_` 20 passed
- [x] The skill's batched-edits guidance teaches `apply_ops` for multi-rename sequences with the eight-rename example — `assets/omp-skills/bgmrat-api/SKILL.md` `Batched edits (apply_ops)` paragraph: the eight `rename_pattern` entries ending the acceptance replay as one batch cost one snapshot, one dirty mark and one history summary versus one each standalone

## Answer

Committed as `cc3d08e` (`feat(play-range): no-op writes leave the song clean; batch-rename tip`), ticket resolution `e2518a6`, and review fix `74cad19` (`fix(range): keep manual GUI handle setters dirty on no-op per review`).

- `src/ui/operations/arrangement_ops.rs`: `set_play_range` and `reset_play_range` only write the range, call `mark_edited`, and stop playback when `changed` is true; no-op calls return the same `changed: false` result with no summary and take no snapshot. The changed-range `Set play range a-b` summary, dirty mark, status/export clear, playback stop and no-snapshot carve-out are unchanged.
- `src/ui/song/range_ops.rs`: the manual GUI handlers keep their historical dirty-on-write behavior on a no-op — reset always (including an empty arrangement, as before), and the `set_play_start`/`set_play_end` handle setters on a non-empty arrangement (empty arrangement remains a silent early return); only the operation API's `set_play_range`/`reset_play_range` align. Covered by `manual_gui_play_range_handlers_keep_their_dirty_no_op_behavior`.
- `src/ui/operations/requests.rs`, `src/ui/api/reference.rs`, `assets/omp-skills/bgmrat-api/SKILL.md`: request docs, both operation-reference entries, and the eight-rename `apply_ops` skill paragraph updated.
- Tests: operation-seam no-op set/reset cleanliness and playback preservation, changed-range summary/dirty/status/export/playback/no-snapshot coverage, manual GUI reset/set-handle parity, batch all-no-op play-range guarantee, API pinning-test updates with clean no-op assertions, and wire-level all-no-op batch coverage.
- Checks after the review fix: `cargo fmt --check` clean; `cargo test` 1142 passed, 0 failed, 3 ignored plus 2 end-to-end passed; `python -B -m unittest discover -s docs/api/tests -t docs/api/tests` 90 passed.
- Code review (skill://code-review, two parallel read-only reviewers over `16983a8...HEAD`):
  - First pass: **Standards — APPROVE** (no hard violations or blockers; four judgement-call notes about duplicated no-op write block/test setup/reference phrasing and the GUI compensation branch). **Spec — one finding** (GUI drag/keyboard handle setters had inherited API no-op cleanliness; conflict with "GUI unchanged" and "manual GUI reset path keeps its own behavior"). Fixed in `74cad19`: `set_play_start`/`set_play_end` now route through `set_manual_play_range` and preserve dirty-on-write on non-empty no-op, with the parity test expanded.
  - Re-review after fix: **Standards — APPROVE** (no hard violations or blockers; remaining notes are judgement calls only). **Spec — APPROVE** (previous finding resolved; no missing requirements, no scope creep, no wrong implementations; verdict "correct", confidence 0.96).
