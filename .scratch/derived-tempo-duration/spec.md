Status: ready-for-agent

# Derived Tempo and Duration Reads (`get_song_duration`, additive generator `bpm`)

## Problem Statement

An API consumer who wants a song's tempo or length must reverse-engineer both. The generator read exposes only the raw `speed`, so the displayed BPM (`28800 // speed`, integer
division) has to be derived from examples, and the only in-app cross-check used to be mutating the tempo with `cycle_song_bpm` — which also clears the stored generator preset,
so the measurement itself disturbs the song. Duration is worse: nothing reports how long the song (or its play range) actually plays. A consumer must assume `seconds_per_bar =
speed / 120` from a few examples and hope no per-step timing override, fractional-carry effect, or play-range subset changes the answer — yet the real step durations live only
inside the compiler, where each step advances a 1/48-unit carry by `note_len = speed * (48 / step_den)` and emits whole ticks by floor-difference, timing resets to the song defaults
at every arrangement slot, and the compiled tick rate is 120 ticks/second. Any hand-derived estimate can therefore silently disagree with playback.

## Solution

Add two additive, side-effect-free reads over the open song, with the compiler as the single source of truth for duration:

- `get_song_duration` (new read op, empty `{}` request) returns the
 song-default tempo block plus the actual compiled length of the configured play range: flat `bpm`, `speed`, `meter`, `step`, `seconds_per_bar`, `play_start`, `play_end`,
 `play_range_bars`, `estimated_seconds`, `looping`, and `has_timing_overrides`.
- `get_song_generator` gains an additive top-level `bpm` field alongside the
 unchanged `generator` object, computed from the song-default speed alone (no compile), so existing consumers of the generator block — including feeding it back into generation
 — are unaffected.

`estimated_seconds` is derived by compiling the song and measuring the play range in `slot_tick_offsets` at 120 ticks/second, so it inherits per-slot timing reset, within-pattern
override carry, and fractional tick carry exactly as playback and export compute them. There is no separate duration walker to drift from the compiler. When the song cannot
be measured honestly — empty arrangement, an inconsistent play range, or a compile failure — the op answers `validation_failed` naming the failure instead of fabricating a
number. No GUI display, no CLI shaped view, and no file-format change are part of this work.

## User Stories

1. As an API consumer, I want `get_song_duration` to report the song's BPM,
 raw speed, meter, and step denominator, so that I do not have to derive BPM from `speed` examples.
2. As an API consumer, I want it to report the theoretical `seconds_per_bar`
 for the song defaults, so that I can size an arrangement before placing any slots.
3. As an API consumer, I want `estimated_seconds` to be the compiled length
 of the configured play range, so that it matches playback and export, timing overrides included.
4. As an API consumer, I want the estimate to cover exactly
 `play_start..=play_end` (also reported as `play_start`, `play_end`, `play_range_bars`) and to echo `looping`, so that a subset range does not silently report the whole arrangement.
5. As an API consumer, I want `has_timing_overrides` to tell me whether any
 pattern inside the play range carries a speed or step-denominator override, so that I know when the theoretical figure diverges from the actual estimate.
6. As a composer scripting the API, I want a step-0 speed override to change
 `estimated_seconds` but not `seconds_per_bar` or `bpm`, so that the song-default block stays the song default.
7. As a composer scripting the API, I want a mid-pattern step-denominator
 override reflected in `estimated_seconds`, so that mixed-step patterns measure as they play.
8. As an API consumer, I want an empty arrangement to answer
 `validation_failed` rather than `estimated_seconds: 0.0`, so that "no song to measure" is never mistaken for a real zero-length result.
9. As an API consumer, I want an uncompilable song (no tones, or a slot
 referencing a missing pattern) to answer `validation_failed` naming the compile failure, with no fabricated estimate.
10. As an API consumer, I want `get_song_generator` to carry a top-level
 `bpm` next to the untouched `generator` object, so that I can read BPM without disturbing the block I may send back to generation.
11. As an API consumer, I want both reads side-effect free — no undo
 snapshot, no dirty marking, no summary — so that measuring a song never changes it (unlike measuring tempo via `cycle_song_bpm`).
12. As an API consumer, I want float fields returned raw (ticks / 120,
 unrounded), so that display rounding stays a presentation concern.
13. As a maintainer, I want duration measured from the compiler's own slot
 offsets rather than a hand-walked reimplementation, so that the read cannot drift from playback when timing rules change.

## Implementation Decisions

- **Result shape (settled; supersedes the recommendations doc).** The
 recommendations doc (`bgmrat-enhancement-recommendations.md`, R1) sketched a nested `play_range {start, end, bars}` object; that variant is explicitly superseded. `get_song_duration`
 returns one flat object, consistent with the codebase `Playback` fields (`play_start`, `play_end`, `looping` — the API spelling `get_playback` already uses, not the file spelling
 `loop`): `{bpm, speed, meter: {num, den}, step, seconds_per_bar, play_start, play_end, play_range_bars, estimated_seconds, looping, has_timing_overrides}`. `meter` is the only
 nested object, mirroring the `Meter` struct; `step` is the song-default step-note denominator (`generator.step`). Types: `bpm`/`speed`/`play_start`/`play_end`/ `play_range_bars`
 integers, `seconds_per_bar`/`estimated_seconds` floats, `looping`/`has_timing_overrides` booleans.
- **Estimator (settled).** Reuse `compile(song)` and its `slot_tick_offsets`
 (`CompiledSong.slot_tick_offsets`: entry `[i]` is slot `i`'s first tick, the final entry is the exclusive end tick — one entry per arrangement slot plus the final end). The play range
 spans `slot_tick_offsets[play_end + 1] - slot_tick_offsets[play_start]` ticks, and `estimated_seconds` is that count divided by `TICKS_PER_SECOND` (120, `src/audio/position.rs`). This
 inherits the compiler's per-slot timing reset (speed/step-denominator/`note_len` and fractional carry reset at each slot in `src/tracker/compile.rs`), within-pattern override
 carry, and floor-difference tick emission (`((carry + note_len) / 48).floor() - (carry / 48).floor()`). Hand-walking per-step overrides in the op layer is explicitly rejected:
 it would duplicate `note_len = speed * (48 / step_den)` and the carry rule and drift from playback. No compiler change is made or needed.
- **Compile consequence (settled).** The whole song is compiled, so a compile
 failure anywhere — including a broken slot outside the play range — answers `validation_failed` with the `CompileError` display string (the mapping `start_song_playback`/`export_song`
 already use), e.g. `NoTone` ("the song library has no tones") or `MissingPattern` ("arrangement references missing pattern …"). No partial or fabricated estimate.
- **`seconds_per_bar` (settled).** The theoretical song-default figure,
 independent of any pattern override: `16 * speed / (120 * step)` in floats, over the song generator defaults. Derivation: one pattern is 16 steps (`PATTERN_STEPS`); per step the
 compiler advances `speed * (48 / step)` 1/48-units, i.e. `speed / step` ticks, so a bar is `16 * speed / step` ticks = `16 * speed / (120 * step)` seconds; for the current defaults
 (`step = 16`) this reduces to `speed / 120`. It does not depend on meter (see `has_timing_overrides` below).
- **`bpm` (settled).** Whole BPM by truncating integer division,
 `28800 / speed`, over the song-default speed — the `src/ui/tracker/resolve.rs::bpm` derivation (checked division, `0` for a zero speed), matching the doc comment in
 `src/model/preset.rs`. In `get_song_duration` it is part of the song-default block. In `get_song_generator` it is a top-level `"bpm"` sibling of `"generator"` in the result JSON
 (`src/ui/api/results_library.rs`), computed from `generator.speed` alone — no compile — leaving the serialized `generator` object byte-identical so it still round-trips into
 generation unchanged. No `bpm` field is added to the `SongGenerator` struct or the song format.
- **`has_timing_overrides` (settled).** True iff any step of any pattern
 referenced by a slot inside `play_start..=play_end` has a non-`None` `speed` or non-`None` `step` (step-denominator) override. Meter overrides are excluded: the compiler's `Row`
 carries only `speed` and `step` (`build_row` drops `step.meter`), so a meter override cannot change any duration. Patterns referenced only outside the play range do not count. The
 scan runs after a successful compile, so every referenced pattern is guaranteed present.
- **Guards and failure order (settled).** (1) No open song → `not_found` via
 `open_song`, as `get_song_generator` does (unlike `get_playback`, this read has nothing meaningful to return song-less). (2) Empty arrangement → `validation_failed` ("the
 arrangement has no slots", the `start_song_playback` wording) — never `0.0`. (3) Play-range handles are assumed valid per load validation (`check_playback`: `0 <= play_start <=
 play_end < arrangement length`, `0/0` when empty), but the op still guards: `play_start > play_end` or `play_end >= arrangement.len()` → `validation_failed` naming the play
 range, before any indexing into `slot_tick_offsets`. (4) Compile, mapping failure as above.
- **Rounding (settled).** The API returns raw `ticks / 120` floats for both
 second fields; no rounding or formatting in the op or encoder. Display rounding belongs to later GUI/CLI work.
- **Read plumbing (settled; mirror `get_playback`, the recent additive
 read).** New `OperationRequest::GetSongDuration` in `src/ui/operations/requests.rs` (app family, beside `GetPlayback`); `Read` classification and stable name `"get_song_duration"`
 in `src/ui/operations/request_meta.rs`; `require_object` parse arm in `src/ui/api/parse_app.rs` (non-object bodies rejected before dispatch, as for every read); dispatch in
 `src/ui/operations/execute.rs` to `app_state_ops::get_song_duration(app: &App)` beside `get_playback`; result as new `AppOutput::SongDuration { … }` in `src/ui/operations/outputs_app.rs`
 with a `None` summary arm (reads carry no `summary` key); flat JSON encoding in `src/ui/api/results_app.rs`; reference entry in `src/ui/api/reference_app.rs` (`APP_OPERATIONS`,
 beside `get_playback`) — its examples flow into the generated operation reference automatically. The estimator lives in the op, not the encoder. One visibility change supports
 reuse without duplicating the constant: widen `TICKS_PER_SECOND` in `src/audio/position.rs` from `pub(super)` to `pub(crate)` (value unchanged); the op must not hardcode a second
 `120.0`. Also update the `get_song_generator` reference entry in `src/ui/api/reference_library.rs` to describe `bpm` and show it in the response example.
- **Acceptance anchor (settled).** Speed 240, meter 4/4, step 16, 10-slot
 play range (`play_start 0`, `play_end 9`), no timing overrides → `bpm 120`, `seconds_per_bar 2.0`, `play_range_bars 10`, `estimated_seconds 20.0`, `has_timing_overrides false`
 (Step 8 of the recommendations doc replay). Per slot: `240 * 48 / 16 = 720` 1/48-units = 15 ticks/step × 16 steps = 240 ticks = 2.0 s; × 10 slots = 2400 ticks = 20.0 s.
- **Format and compatibility.** No schema, serialization, or format-version
 change. Both changes are additive API surface only; every existing result keeps its current keys and values.

## Testing Decisions

- A good test asserts observable behavior through public seams: the
 operation output at the `execute` seam, the encoded JSON at the HTTP seam, and side-effect state (`dirty`, undo/redo, `summary()`, absence of the `summary` key). Expected seconds
 are hand-computed tick totals / 120 — never recomputed by calling `compile` in the test — and no test asserts private helper structure.
- **Duration behavior** (extend `src/ui/operations/tests/app_family.rs`, reusing its `playable_app` fixture; set generator speed/meter/step, playback range/looping, and pattern
 steps directly on the fixture song):
  - Anchor: speed 240, meter 4/4, step 16, 10 slots in range, no overrides → the full flat result (`bpm 120`, `seconds_per_bar 2.0`, `play_range_bars 10`,
   `estimated_seconds 20.0`, `looping` echoed, `has_timing_overrides false`).
  - Step-0 speed override: `estimated_seconds` changes and `has_timing_overrides` flips true; `seconds_per_bar` and `bpm` stay at song-default values.
  - Mid-pattern step-denominator override: `estimated_seconds` matches the compiler's `note_len` rule (later steps carry the new denominator within that slot only).
  - Meter-only override: `estimated_seconds` unchanged, `has_timing_overrides false` — pinning the meter exclusion.
  - Play-range slice: with more slots than the range covers, `estimated_seconds` covers only `play_start..=play_end`, and an override on a pattern referenced only outside the
   range does not set `has_timing_overrides`.
  - Empty arrangement → `validation_failed` (assert the code), not a zero estimate; inconsistent range (set directly on the in-memory song) → `validation_failed`.
  - Compile failure (arrangement referencing a missing pattern id, or an empty tone library) → `validation_failed` naming the failure, and no duration result.
  - Side-effect free: `dirty` unchanged, undo/redo empty, `summary()` `None` — mirroring the existing playback/settings read test.
- **Generator `bpm` and encoding:** in
 `src/ui/api/tests/library_generator.rs`, assert `get_song_generator` result top-level `bpm` equals `28800 // speed` for the fixture song, the `generator` object is unchanged
 (still carries `speed`, no `bpm` key inside), and the read stays summary-free with no dirty/undo change. In `src/ui/api/tests/app_family.rs`, beside the `get_playback` HTTP test,
 assert the encoded `get_song_duration` JSON (floats as numbers, no `summary` key).
- **Inventory/reference:** update the pinned operation-name list and
 request-examples list in `src/ui/api/tests/reference.rs` (entry beside `get_playback`, matching `APP_OPERATIONS` order) and the classification/name cases in
 `src/ui/operations/tests/app_family.rs` (`GetSongDuration`, `Read`, `"get_song_duration"`). The reference test cross-checks the table against dispatch both ways, so a missing
 parse, dispatch, or reference entry fails there.

## Out of Scope

- GUI transport-bar duration display (recommendations doc Phase 4; e.g.
 `120 BPM · 0:20` in the transport bar). This spec adds only the reads a later GUI ticket can reuse.
- CLI shaped views, including the C5 `generator` line
 `speed=240 (120 BPM)` — a follow-up ticket once the `bpm` field lands. No new literal `call("get_song_duration", …)` in `docs/api/bgmrat_api.py` and no `READ_OPS` change here;
 the `op get_song_duration` passthrough reaches the new op as-is.
- `analyze_song` and generation warnings (R2), which may later reuse these
 fields.
- A separate whole-arrangement duration, per-slot durations, or durations
 for tracker/preview playback: only the open song's configured play range is measured.
- Display rounding/formatting of seconds (minutes:seconds, trailing
 zeros); the API returns raw floats.
- Any change to compiler timing arithmetic, the 120 tick rate, the song
 file format, or the `get_song` document shape; the Songs-list BPM column and other existing tempo displays are unchanged.

## Further Notes

- The invariant this spec leans on: the compiler is the only place step
 timing is interpreted (`note_len = speed * (48 / step_den)`, floor-difference ticks, per-slot reset to song defaults). Any future timing-rule change flows into `estimated_seconds`
 automatically; a hand-walked estimator would need a matching change in two places.
- `seconds_per_bar` uses the pattern's fixed 16 steps, not the meter: a
 pattern is one bar of exactly 16 steps in the model, and the compiler ignores meter for timing (`Row` carries no meter). `meter` is reported as part of the song-default tempo
 block a consumer asked for, not because it enters the arithmetic.
- Because the estimator compiles the whole song, `get_song_duration`
 doubles as an honest "can this song play, and how long is its play range" read: a song that cannot compile at all reports `validation_failed` even if the broken slot sits outside
 the play range.
- The recommendations doc proposed walking overrides "using the same
 step-duration function as the playback scheduler"; reusing `compile`'s `slot_tick_offsets` satisfies that intent more strongly — there is no second step-duration function to
 keep in step.
