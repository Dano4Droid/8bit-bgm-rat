Status: resolved

# 02: Whole-candidate stats on regeneration previews, echoed on commit

**What to build:** Auditioning a regeneration seed shows the whole candidate,
not just its melody. The dry-run `candidate` object of `regenerate_pattern`
and `regenerate_arrangement_slot` gains `bass_onsets`, `sub_onsets` and
`drum_onsets` beside the existing `melody_onsets`, `melody_pitches` and
`warnings`. Commit results of both operations echo the identical candidate
object beside `warnings`, so the caller confirms "the commit did what the
preview said" without a post-commit re-read.

The candidate object becomes
`{melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets,
warnings}` — three additive keys, existing keys unchanged, `warnings`
unchanged (same shipped three melody rules, melody-only).

Counting is one honest rule for all four lanes: a stored cell counts when its
note is a pitch or a drum key; holds and rests are not onsets. This extends
the melody rule (stored pitch notes only) to pitched and percussion lanes,
matching how the pattern stats view counts lanes. The three new keys are
always present, never omitted: a lane with no stored cells counts `0`; a
layout without the lane generates no cells for it, except lanes kept verbatim
by freeze, which count their stored cells even when the candidate's layout
disables that lane (ADR 0001). Counts come from the same post-freeze
candidate the melody stats already use — frozen lanes count as stored,
overridden rows and parameters count as overridden — so preview numbers
describe exactly what commit will write. The reverb lane is deliberately
excluded from candidate stats (melody/bass/sub/drums only); reverb emptiness
stays the analysis read's job.

Reference and skill updates land in this ticket: the `regenerate_pattern`
and `regenerate_arrangement_slot` reference entries (candidate field
spelling and the commit-echo shape); the skill's audition guidance updated
from melody-only candidate fields to the whole-candidate block.

**Blocked by:** 01 (`generate_song` stored-block path; the two tickets share
generator-operations plumbing, result encoding, the reference table and the
skill file, landing one at a time in dependency order).

- [x] Dry-run `candidate` of `regenerate_pattern` carries exactly `{melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets, warnings}` — new keys always present, melody keys and warnings unchanged — `regenerate_preview_and_commit_shapes_over_the_wire` pins the exact six-key candidate list and asserts the three new keys are always present numbers
- [x] Dry-run `candidate` of `regenerate_arrangement_slot` carries the identical candidate shape — `wire_dry_run_and_commit_shapes_for_unique_and_shared_slots` pins the same six-key list on both unique and shared sources
- [x] Commit results of both operations carry the identical candidate object beside `warnings`, matching the numbers the preview of the same seed promised — `regenerate_preview_and_commit_shapes_over_the_wire` and the slot wire test assert `commit["candidate"] == preview["candidate"]`; operation-seam `dry_run_after_freeze_reports_final_candidate_stats_and_matches_commit`, the preview-equality tests and the lane-stats echo checks assert the same property at the operation seam
- [x] Onset counting: a stored pitch or drum-key cell counts; holds and rests do not; counts match hand-computed expectations for the same pattern (and agree with the pattern stats view's counting) — `regenerate_lane_stats_tests::frozen_lanes_count_stored_cells_by_one_rule_across_all_four_lanes` (hand-set lanes frozen: melody 3/bass 3/sub 2/drums 3 with holds and rests excluded); `preview_counts_match_the_committed_steps_the_stats_view_counts` counts the committed stored steps by the stats view's non-null, non-`-1` rule and agrees with the echoed candidate
- [x] A layout without the sub lane reports `sub_onsets: 0` when no stored cells exist — `a_lane_without_stored_cells_counts_zero_even_when_the_layout_lacks_it` (both the no-cells case and the stored-cells-regenerated-away case)
- [x] Freeze preserving a lane's stored cells keeps them in the counts even when the candidate's layout disables that lane (ADR 0001); counts use the post-freeze candidate — `frozen_sub_counts_its_stored_cells_even_when_the_layout_disables_sub` (freeze sub + `layout: {sub:false, drums:true}` → `sub_onsets` 2, commit echoes it, result layout `DRUMS`)
- [x] An overridden row (e.g. `drums_row: "final"`) is counted as overridden — the numbers describe what commit will write — `an_overridden_drums_row_counts_what_commit_writes` (final row 8, basic row 7, hand-computed from the default library rows; commit echoes the preview)
- [x] Melody counting keeps its exact existing semantics (stored pitch notes only; holds and rests excluded); melody warnings unchanged — all pre-existing melody-stat, preview, freeze, slot and generation-warning tests pass unchanged (1139 passed, 0 failed); `candidate_stats` reuses `melody_stats`/`melody_warnings`
- [x] Dry-run side-effect rules unchanged: no snapshot, dirty mark, playback stop, marker clear, tracker refresh, summary or chat-history entry — `dry_run_previews_without_any_live_side_effects_or_summary` and the slot dry-run side-effect test still assert the full side-effect list and pass; dry-run JSON carries no `summary` key (wire tests)
- [x] The exact-key wire tests for both preview shapes move to the new key set; the two reference entries and the skill audition guidance document the whole-candidate shape and the commit echo — wire tests assert the six-key candidate list plus the `candidate` commit key; `reference_documents_regenerate_seed_conflict_dry_run_and_effective_seed` and `reference_documents_regenerate_arrangement_slot_contract` pin the new needles (counting rule, freeze precedence, echo); the skill's dry-run bullet and audition bullet carry the whole-candidate block and the commit echo

## Answer

Committed as `bc32f56` (feat): whole-candidate stats on regeneration previews, echoed on commit.

- Shared counting helper `lane_onsets` + `is_onset` and the `CandidateStats`/`candidate_stats` collector live in `src/model/melody.rs` — one rule for all four lanes (pitch or drum key; holds/rests excluded), melody stats and warnings reused, no second formula. Reverb excluded by construction.
- The four `OperationOutput` variants (`src/ui/operations/outputs.rs`) now carry the candidate: previews as `candidate: CandidateStats`, commits replacing their flat `warnings` with the same `candidate` (top-level `warnings` stays in the JSON beside the echoed object). Preview construction sites in `generator_ops.rs` read the same post-freeze `fresh` pattern the melody stats already used, so frozen lanes count as stored and overridden rows as overridden.
- Serialization in `results_library.rs` renders the six-key candidate object on dry-runs and echoes it beside `warnings` on commits (both operations). Marker fields and all other commit fields unchanged.
- Reference entries for both operations and the skill's audition/dry-run guidance updated to the whole-candidate block and the commit echo; the reference parse/inventory tests stay green.
- Tests: new `regenerate_lane_stats_tests.rs` (hand-computed four-lane counts, zero-count lanes, ADR-0001 freeze precedence, overridden rows, preview↔commit echo, stats-view agreement); both wire tests moved to the exact new key sets with echo assertions; existing preview/freeze/overrides/slot tests updated to the new variant fields with the echo property asserted where they already compared preview to commit.
- Checks: `cargo fmt --check` clean; full `cargo test` 1139 passed, 3 ignored, 2 end-to-end (ticket-01 baseline was 1134 passed — the 5 new lane-stats tests added); Python CLI suite 90 passed.
- Code review (skill://code-review, two parallel read-only reviewers over `2c6d779...HEAD`): **Standards — APPROVE** ("no actionable violations introduced"; two P3 context notes: pre-existing src files over the hard ceiling, and `src/ui/api/tests/reference.rs` now exactly at the 600-line test ceiling). **Spec — APPROVE** ("all requirements implemented; no missing/partial items, no scope creep, no wrong implementations"; one P3 informational note about the stats-view agreement test computing expectations with a test-local replica — deliberate cross-surface check). No blocker/major findings; nothing to fix.