# 01: Melody warnings on `generate_song` and `regenerate_pattern` results

**What to build:** An additive `warnings: string[]` field on the `generate_song` and `regenerate_pattern` operation results, computed inside the generator operations from the patterns just generated, so an agent learns immediately when generation produced a degenerate melody lane instead of having to fetch the song and audit it by hand. Warnings never fail the operation: generation still commits with one undo snapshot and dirty exactly as today. This slice is independent of any future `analyze_song` reading operation and can land before it.

**Blocked by:** None (can precede the full analyze work).

**Status:** ready-for-agent

- [ ] `generate_song` result gains `"warnings": [...]` covering every generated pattern
- [ ] `regenerate_pattern` result gains `"warnings": [...]` scoped to that one regenerated pattern only
- [ ] `warnings` is emitted always — empty array when clean — on both ops (pinned for result shape stability); no existing result fields change, no field is removed or renamed
- [ ] Output plumbing: `SongGenerated` and `PatternRegenerated` (`src/ui/operations/outputs.rs`) carry `warnings: Vec<String>`
- [ ] `summaries.rs`: check whether the new field affects `summary()` (it must not — chat summaries stay "Generated song" / "Regenerated pattern \"…\""; warnings are result data, not history entries)
- [ ] Encoder plumbing: `src/ui/api/results_library.rs` emits `"warnings"` for both variants (currently `SongGenerated {patterns, bars}` and `PatternRegenerated {pattern_id, name, keep_seed}` — extend, don't restructure)
- [ ] Reference plumbing (verified: both entries in `src/ui/api/reference_library.rs` enumerate result fields in prose and example): descriptions and response examples for `generate_song` and `regenerate_pattern` document `warnings`, including the always-present (possibly empty) array
- [ ] Parse layer unchanged: no request-shape change for either op; confirm no parse test pins the old response examples beyond the additive key
- [ ] Taxonomy — at most one melody warning per pattern, precedence empty > single-pitch > sparse:
  - empty: melody onsets == 0 → `pattern <id> (<name>): melody lane empty`
  - single-pitch: onsets >= 1 and all onsets share one pitch → `pattern <id> (<name>): single-pitch melody`
  - sparse: 2..=3 onsets spanning >= 2 pitches → `pattern <id> (<name>): sparse melody (<n> onsets)`
  - precedence consequences: 0 onsets yields only the empty warning (not single-pitch); exactly 1 onset yields single-pitch (not sparse); 2–3 onsets at one pitch yield single-pitch, not sparse
- [ ] Onset definition over the pattern's 16 steps (`PATTERN_STEPS` in `src/model/song.rs`; generated patterns are always one bar — `src/generator/one_bar.rs`, `build_steps` in `src/generator/steps.rs`): a step whose melody lane note is `LaneNote::Pitch` counts as one onset carrying that int pitch; `LaneNote::Hold` (generator raw `None`) and `LaneNote::Rest` (raw `-1`) count as nothing. Pitch comparisons use int pitches only. Compute from the stored `Pattern.steps` melody lane — the direct output of `pitch_note` — not from raw generator arrays
- [ ] Computation site: `src/ui/operations/generator_ops.rs` only —
  - `generate_song_op`: compute from `generated.patterns` *before* `apply_generated_song` consumes them (today's result carries only the pattern count, so the patterns must be read while still in hand)
  - `regenerate_pattern_op`: compute from the fresh pattern before `replace(app, fresh)`
  - Not in the CLI and not in the results encoder: the encoder only serialises what the op produced
- [ ] Warning order for `generate_song` follows the generated patterns' order; ids/names in the strings are the patterns' final id/name (a regenerated pattern keeps its existing id/name, set before `replace`)
- [ ] Warnings never change the outcome: the commit, the single `push_undo`, dirty marking, and playback-stop behaviour of both ops are exactly as today; a warning is result data, never an `OperationError`
- [ ] Out of scope: no `analyze_song` / analysis read operation; no loop-seam, `drum_fill`, or bass-lane checks; no warnings on `generate_pattern` or `rebuild_pattern`; no GUI display of warnings; no taxonomy changes beyond the three melody cases above
- [ ] Tests — empty: a generated pattern with zero melody onsets (Hold/Rest across all 16 steps) asserts `pattern <id> (<name>): melody lane empty` and only that warning
- [ ] Tests — single-pitch: onsets at one pitch only (including the exactly-1-onset case) assert `single-pitch melody`
- [ ] Tests — sparse: 2 and 3 onsets spanning ≥2 pitches assert `sparse melody (<n> onsets)` with the correct count
- [ ] Tests — clean: a normal generated pattern (≥4 onsets, varied pitches) asserts `"warnings": []`
- [ ] Tests — regenerate scope: a degenerate regenerated pattern warns; a clean regenerated pattern yields `[]` even when other patterns in the song are degenerate
- [ ] Tests — shape: `warnings` key present (array) on both ops' results in every case above; existing result-shape assertions updated additively only
- [ ] Tests — Hold/Rest are not onsets: a melody lane of only `LaneNote::Hold`/`LaneNote::Rest` steps (with pitches elsewhere in the step, e.g. bass) still counts as empty for the melody warning
- [ ] Tests — warning strings asserted verbatim, including pattern id, name in parentheses, and the sparse count; multi-pattern `generate_song` asserts one warning per degenerate pattern, in generated order
- [ ] Existing `generate_song`/`regenerate_pattern` API tests pass with only additive `warnings` assertions (no existing field, snapshot, or dirty expectation changes)
- [ ] Chat-summary behaviour unchanged: `generate_song`/`regenerate_pattern` during a run still record exactly their existing single summaries, warnings or not
- [ ] Files touched are the pinned set only: `generator_ops.rs` (computation), `outputs.rs`, `results_library.rs`, `reference_library.rs`, plus tests — no CLI file, no generator-engine change, no new read operation
- [ ] Quality gate passes (`cargo test`, `cargo fmt --check`)

**Verified source facts (do not re-derive):**
- Today `SongGenerated { patterns, bars }` carries only the pattern *count* (`generator_ops.rs` `generate_song_op`); warnings must be computed from `generated.patterns` before `apply_generated_song` consumes them
- `regenerate_pattern_op` builds `fresh: Pattern`, fixes id/name, then `replace(app, fresh)` — compute warnings from `fresh` before the replace
- Stored patterns are always 16 steps: `PATTERN_STEPS = 16` (`src/model/song.rs`); `build_steps` (`src/generator/steps.rs`) emits exactly `PATTERN_STEPS` steps per generated pattern
- Onset mapping is already done by `pitch_note` (`src/generator/steps.rs`): raw `Some(-1)` → `LaneNote::Rest`, raw `Some(n>=0)` → `LaneNote::Pitch(n)`, raw `None` (and any other) → `LaneNote::Hold`; the stored melody lane is therefore the onset source, no raw-array access needed
- Results encoder: `src/ui/api/results_library.rs` (`SongGenerated`/`PatternRegenerated` arms); reference entries enumerate result fields: `generate_song` / `regenerate_pattern` in `src/ui/api/reference_library.rs`
- This is a ticket-only slice by design: no `spec.md` exists yet for generation warnings, and none is needed for this taxonomy; a later R2 spec for the full analysis surface should reuse these exact strings and precedence rather than inventing parallel ones
- Fixture strategy: prefer driving the existing API generator tests' params/library fixtures (which already produce degenerate melodies for retry/guard tests where reachable) and, where params cannot force a degenerate lane, construct the degenerate pattern through the existing generator-op test helpers rather than adding a production test seam
