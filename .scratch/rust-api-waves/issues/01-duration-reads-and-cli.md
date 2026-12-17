# 01: Duration reads, generator BPM view, and skill duration guidance

**What to build:** An agent can learn a song's BPM and the actual compiled length of its play range through the API — instead of deriving tempo from examples or mutating tempo to measure it — and the CLI and skill teach that read end-to-end: the `generator` view shows BPM beside speed, and the skill's interim hand-derived duration recipe is replaced by the real read.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] New `get_song_duration` read returns the flat shape `{bpm, speed, meter: {num, den}, step, seconds_per_bar, play_start, play_end, play_range_bars, estimated_seconds, looping, has_timing_overrides}` — no nested play-range object
- [ ] `estimated_seconds` is measured from the compiler's own slot tick offsets over the play range divided by the single tick-rate constant (crate-visible; no second hardcoded copy); no hand-walked override reimplementation in the operation layer
- [ ] `seconds_per_bar` is the theoretical song-default figure (`16 * speed / (120 * step)`), independent of overrides and meter; `bpm` is truncating checked `28800 / speed` (0 for zero speed); `play_range_bars = play_end - play_start + 1`
- [ ] `has_timing_overrides` is true iff any step of any pattern referenced inside the play range has a non-empty speed or step-denominator override; meter overrides do not count
- [ ] Guard order: no open song → `not_found`; empty arrangement → `validation_failed` ("the arrangement has no slots", never 0.0); inconsistent play range → `validation_failed` before any offset indexing; compile failure anywhere → `validation_failed` naming the failure, no fabricated estimate
- [ ] `get_song_generator` gains top-level `bpm` beside the unchanged `generator` object (byte-identical, still round-trippable); no struct/serializer/format change
- [ ] Both reads are side-effect free: no snapshot, no dirty marking, no summary
- [ ] CLI `generator` view shows e.g. `speed = 240 (120 BPM)` from the additive field — no tempo table duplicated in Python; CLI `song` view unchanged (single-call invariant preserved, no duration there)
- [ ] Python duration golden test pins the anchor (speed 240, 4/4, step 16, 10-slot range → `120 BPM`, `2.0` s/bar, `20.0` s) through the existing harness; README CLI docs updated
- [ ] Skill: interim duration table/recipe section deleted and replaced with `get_song_duration` + generator `bpm` guidance (incl. empty-arrangement and compile-failure refusals)
- [ ] Operation reference entries/examples updated (new read + `bpm` field); name inventories cover the new op
- [ ] Tests: anchor; step-0 speed override moves estimate not song-defaults; mid-pattern step-denominator override; meter-only override excluded; play-range slice; empty/inconsistent range; compile failure; side-effect freedom — expected seconds hand-computed, never recomputed via the compiler
- [ ] `cargo test`, `cargo fmt --check`, and the Python suite all pass
