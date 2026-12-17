# 01: Derived tempo and duration reads

**What to build:** Two additive, side-effect-free reads over the open song. `get_song_duration` (new op) reports the song-default tempo block (BPM, raw speed, meter, step
denominator, theoretical `seconds_per_bar`) plus the actual compiled length of the configured play range (`play_start`, `play_end`, `play_range_bars`, `estimated_seconds`,
`looping`, `has_timing_overrides`), measured from `compile(song)`'s `slot_tick_offsets` at 120 ticks/second. `get_song_generator` gains a top-level `bpm` beside its unchanged
`generator` object. Spec: `.scratch/derived-tempo-duration/spec.md` — its Implementation Decisions are settled; implement them as written, do not re-open them.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] `get_song_duration` returns the flat shape `{bpm, speed,
 meter:{num,den}, step, seconds_per_bar, play_start, play_end, play_range_bars, estimated_seconds, looping, has_timing_overrides}` — no nested `play_range` object; the
 recommendations doc variant is superseded.
- [ ] `estimated_seconds` reuses `compile(song)`: ticks =
 `slot_tick_offsets[play_end + 1] - slot_tick_offsets[play_start]`, seconds = ticks / `TICKS_PER_SECOND`. No hand-walked override reimplementation in the op layer; no compiler change.
- [ ] Widen `TICKS_PER_SECOND` in `src/audio/position.rs` from `pub(super)`
 to `pub(crate)` so the op reuses the one constant instead of hardcoding a second `120.0`.
- [ ] `seconds_per_bar = 16 * speed / (120 * step)` over the song-default
 generator values, independent of overrides and of meter; `play_range_bars = play_end - play_start + 1`; `looping`, `play_start`, `play_end` echo the song's playback settings.
- [ ] `bpm = 28800 / speed` (truncating, checked division as in
 `src/ui/tracker/resolve.rs::bpm`) in both reads.
- [ ] `has_timing_overrides` is true iff any step of any pattern referenced
 inside `play_start..=play_end` has non-`None` `speed` or `step`; meter overrides excluded (the compiler `Row` carries no meter).
- [ ] Guard order: no open song → `not_found` via `open_song`; empty
 arrangement → `validation_failed` ("the arrangement has no slots"), never `0.0`; inconsistent range (`play_start > play_end` or `play_end >= arrangement.len()`) → `validation_failed`
 naming the play range, checked before indexing `slot_tick_offsets`; compile failure → `validation_failed` with the `CompileError` display string and no fabricated estimate.
- [ ] Plumb the op mirroring `get_playback`:
 `OperationRequest::GetSongDuration` in `src/ui/operations/requests.rs`; `Read` classification + name in `src/ui/operations/request_meta.rs`; `require_object` parse arm in
 `src/ui/api/parse_app.rs`; dispatch in `src/ui/operations/execute.rs`; handler `get_song_duration` in `src/ui/operations/app_state_ops.rs`.
- [ ] Add `AppOutput::SongDuration { … }` in
 `src/ui/operations/outputs_app.rs` with a `None` summary arm (reads carry no `summary` key), and its flat JSON encoder (raw floats, no rounding) in `src/ui/api/results_app.rs`.
- [ ] Add the `get_song_duration` entry to `APP_OPERATIONS` in
 `src/ui/api/reference_app.rs` beside `get_playback`, with request/response examples showing the flat shape.
- [ ] Additive generator `bpm`: in `src/ui/api/results_library.rs` add
 top-level `"bpm"` beside `"generator"` in the `get_song_generator` result; the serialized `generator` object stays byte-identical (no `bpm` key inside it, no `SongGenerator`
 struct or file-format change). Update the `get_song_generator` description/response example in `src/ui/api/reference_library.rs` to show `bpm`.
- [ ] Both reads are side-effect free: no undo snapshot, no dirty marking,
 no summary.
- [ ] Behavior tests in `src/ui/operations/tests/app_family.rs` (reuse
 `playable_app`): anchor speed 240 / meter 4/4 / step 16 / 10-slot range → `bpm 120`, `seconds_per_bar 2.0`, `estimated_seconds 20.0`, `has_timing_overrides false`; step-0 speed
 override moves `estimated_seconds` but not `seconds_per_bar`/`bpm`; mid-pattern step-denominator override moves `estimated_seconds`; meter-only override does not; play-range
 slice covers only the range and ignores overrides outside it; empty arrangement and inconsistent range → `validation_failed`; uncompilable song → `validation_failed` naming
 the failure; read leaves dirty/undo untouched. Expected seconds are hand-computed (ticks / 120), never recomputed via `compile`.
- [ ] HTTP-seam tests: encoded `get_song_duration` JSON in
 `src/ui/api/tests/app_family.rs` (floats as numbers, no `summary` key), and in `src/ui/api/tests/library_generator.rs` assert top-level `bpm` on `get_song_generator`, unchanged
 `generator` object, still summary-free and side-effect free.
- [ ] Inventory updates: operation-name list and request-examples list in
 `src/ui/api/tests/reference.rs` (entry beside `get_playback`, matching `APP_OPERATIONS` order) and the classification/name case in `src/ui/operations/tests/app_family.rs`.
- [ ] Out of scope — do not touch: GUI transport-bar duration display, CLI
 shaped views / C5 `speed=240 (120 BPM)` line and `READ_OPS`, `analyze_song` (R2), compiler arithmetic, song file format.
