# KISS & Optimization Analysis — 8bit-bgm-rat

Read-only codebase analysis (2026-12-18, base HEAD `dc30462`). Findings marked **verified** were confirmed directly against source; items flagged **hypothesis** come from static scan without runtime profiling and should be measured before implementation. Implementation results and outcomes were appended on 2026-12-18 (up to HEAD `20823e9`); see the final section.

## Codebase shape

- 46,165 non-test Rust LOC vs 43,202 test LOC (~48% tests), 1,218 `#[test]`s, 90 Python tests.
- `src/ui` dominates: 36,243 LOC — operations 8,194, api 4,960, library 4,604, chat 4,574, tracker 2,895, regeneration 1,433, song 1,240, generator 1,106.
- 11 non-test files exceed the 400-line ceiling: `parse_library.rs` (489), `library_edit_ops.rs` (469), `chord_ops.rs` (467), `generator_ops.rs` (466), `reference_library.rs` (446), `outputs.rs` (434), `execute.rs` (425), `input_view.rs` (415), `model/song.rs` (414), `results.rs` (406), `summaries.rs` (401). 31 more are in 300–400.
- Largest function bodies (heuristic): `operations/summaries.rs:30` `summary` (~357), `operations/execute.rs:28` `execute_inner` (~293), `api/parse_library.rs:170` (~209), `song.rs:65` `draw` (~201).
- `Cargo.toml` has no `[profile.release]` tuning; no `TODO`/`FIXME` or stray non-test `unwrap` markers; no clippy config.
- Python CLI: `docs/api/bgmrat_api.py` 841 lines; tests 1,770 lines across 4 files. Single-file exception documented at `bgmrat_api.py:24-27`.
- 1,218 Rust tests organized under per-feature `tests/` dirs; shared helpers in `ui/app/tests/mod.rs`, `ui/api/tests/mod.rs`, `ui/operations/tests/mod.rs`.

## Constraints to preserve

- **ADR 0001** (`docs/adr/0001-arrangement-slot-regeneration.md`): song format stays v1, no persisted override/recipe map, regeneration produces ordinary concrete patterns, freeze resolves against effective layout, GUI and API share regeneration operations.
- `docs/api/bgmrat_api.py` single-file exception: tighten helpers inside the file; do not split it.
- Existing drift tests pin operation catalogs (`src/ui/api/tests/reference.rs:139`, `src/ui/api/tests/cli.rs`, `src/ui/operations/tests/mod.rs:116`). Do not add another canonical operation-name table.

---

## KISS findings (ranked)

### 1. Generator and preset range validation is re-implemented in the operations layer — **verified**

- `src/ui/operations/generator_validation.rs:18-59` restates `bass_quantize`, `bass_final_bar`, `drums_final_bar`, `melo_lowest_note`, `melo_density`, `transpose`, layout and preset checks that already exist in `src/model/validation/generator.rs:62-148` (`check_generator_ranges`, `check_bass_quantize`, `check_lowest_note`, `check_density`).
- `generator_validation.rs:60-85` duplicates timing checks (`check_speed`/`check_meter`/`check_step_denominator` in `src/model/validation/mod.rs:154-227`).
- `src/ui/operations/library_edit_ops.rs:52-82` repeats preset range rules, and `:81-116` duplicates the library-reference loop in `generator_validation.rs:101-139`.
- **Why it hurts:** same rules live in three places; changing a range or wording risks drift.
- **Recommendation:** implement `validate_params` via model `check_generator_ranges`/individual `check_*` helpers, mapping `ValidationError` into `validation_failed`; replace preset checks with the same helpers; extract one `require_library_refs`. **Risk:** error text changes; one test pins a substring (`ui/operations/tests/generate_stored_block_tests.rs:67`).

### 2. Overlay ownership and precedence encoded in five separate condition chains — **verified**

- `src/ui/app.rs:300-311` hard-codes `help > regeneration > tracker > generator > tab` in `current_screen`.
- `src/ui/input.rs:107-118` and `:134-143` repeat the regeneration/tracker/generator dispatch chain; `:198-213` repeat the same predicates for `chat_owns_input` and `overlay_owns_input`. `regeneration::key`, `tracker::key`, `generator::key` return `bool` that callers ignore.
- Layers are real: Tracker can stay live under an open regeneration overlay (`src/ui/regeneration/tracker.rs`).
- **Recommendation:** one `App::active_overlay() -> ActiveOverlay` helper (`Help | Regeneration | Tracker | Generator | Page(Tab)`) reused by `current_screen`, `handle_key`, `chat_owns_input`, `overlay_owns_input`. Do not flatten storage into one enum; tracker/regeneration can coexist. Preserve exact order: help, chat focus intercept, regeneration, tracker, generator.

### 3. Screen registry literal duplicated for Windows and non-Windows — **verified**

- `src/ui/screen.rs:110-163` (`#[cfg(windows)] SCREENS: [ScreenEntry; 10]`) and `:165-224` (`#[cfg(not(windows))]` 9 entries) repeat the same nine `ScreenEntry` literals; title strings duplicate `Tab::label` (`:70-83`).
- **Recommendation:** one base array/slice of nine shared entries plus `#[cfg(windows)]` Chat entry; derive tab titles from `Tab::label` where applicable. No behavior risk.

### 4. API field helpers and layout parsing duplicated — **verified**

- `optional_u16` exists in both `src/ui/api/fields.rs:256` and `parse_library.rs:47`; `optional_u32`/`required_u16`/`parse_object` in `parse_library.rs:463-487` duplicate `parse_generator.rs:20,34,90`; `optional_u8_in` (`parse_library.rs:453`) duplicates `fields::optional_u8` intent.
- Layout decoding exists four ways: `fields::layout_field` (`fields.rs:170`), `parse_library::layout_optional` (`:71`), `parse_generator.rs:216-228`, and a strict hand-rolled parser in `parse_regeneration.rs:109-147`.
- **Recommendation:** move `optional_u32`, `required_u16`, `optional_u8_in`, `parse_object` into `fields.rs`; one layout helper with an explicit strict variant for regeneration overrides. Preserve null and strict-error semantics; tests in `api/tests/regenerate_overrides.rs` and `library_generator.rs` pin these.

### 5. `apply_ops` constructs three full copies of the song and a 60-field `App` — **verified**

- `src/ui/operations/batch.rs:45-46`: `baseline = open_song(app)?.clone()`, then `transaction_app(app, baseline.clone())` — live song, baseline, transaction are three full copies (each song embeds its library).
- `transaction_app` (`:147-207`) manually initializes almost every `App` field, including `builtin: live.builtin.clone()` (`:154`) and `generator: live.generator.clone()` (`:195`), plus inert `ApiServer::new()`/`OmpRunner::new()`. Every new `App` field forces an edit here.
- **Recommendation:** drop `baseline` (compare transaction song against still-untouched `live.song` before commit); introduce a smaller `OperationContext`/`DocumentState` the operations actually use, or an `App` constructor over a song. Share builtin via `Arc`/borrow if feasible. **Risk:** medium — preserve rollback atomicity, single-snapshot, latest-warning replay order, filename/audio position/follow-ups.

### 6. Regeneration form freeze state encoded four times — **verified**

- `src/ui/regeneration/form/mod.rs:48-53` has six named booleans plus `freeze_channel: [bool; 4]`; `freeze_tokens()` (`:126-143`), `freeze_slot()` (`:145-158`), and `display.rs:11-24` `freeze_state()` repeat the same ten-row match.
- **Recommendation:** one `freeze: [bool; 10]` (or `FreezeSelection`) with `Row::freeze_index() -> Option<usize>`; derive tokens/display/toggle/clear from one table. Keep row-order token ordering (`form/mod.rs:220-233` pin).

### 7. `GeneratorForm` repeats the generator field list across conversions — **verified**

- `src/ui/generator/form/mod.rs:56-84` (`from_generator`), `:85-110` (`to_generator`), `:111-129` (`params`) each copy ~20 fields; `apply_preset` (`:180-193`) copies 11. `SongGenerator` already has `GeneratorParams::from(&SongGenerator)` (`src/model/song.rs:116`). `src/ui/library/presets.rs:41-59` builds a synthetic `SongGenerator` just to feed the form.
- **Recommendation:** embed canonical `SongGenerator`/`GeneratorParams` in `GeneratorForm`, keeping overlay-only fields (`pattern_chord`, `pattern_entry`, `keep_notes`); shared `preset_params(&Preset)` conversion. **Risk:** medium — preserve `preset: None` on edit, `pattern_entry` clamping, `keep_notes = true`.

### 8. Chord-progression ops repeat the same transaction block eight times — **verified**

- `src/ui/operations/chord_ops.rs`: `set_chord_bars` `:34-63`, `add_chord_entry` `:97-147`, `delete_chord_entry` `:149-189`, `set_chord_entry_loc` `:191-240`, `toggle_chord_entry_kind` `:242-281`, `set_chord_entry_repeat` `:283-324`, `set_chord_entry_mask` `:326-369`, `apply_role` `:392-458` all clone→validate candidate→snapshot/install→dirty→output.
- **Recommendation:** extract `commit_chord_change(app, id, current, changed, mode)` owning clone compare, snapshot decision, write, `mark_edited`; callers keep validation and output construction. Preserve repeat-row no-snapshot carve-out (`SnapshotMode`) and output `name`/`changed` fields.

### 9. Play-range wrappers duplicate manual no-op carve-out — **verified**

- `src/ui/song/range_ops.rs:18-28` (`reset_play_range`) and `:52-61` (`set_manual_play_range`) both special-case `PlayRangeUpdated { changed: false }` into `mark_edited()` with near-identical comments; underlying changed-only rule lives separately in `operations/app_state_ops.rs:220-243,276-306`.
- **Recommendation:** collapse UI wrappers onto one private `execute_manual_play_range(request)` helper; keep the manual carve-out distinct from API operation behavior and preserve empty-arrangement early return.

### 10. BPM formula four times; note-name tables three times — **verified**

- `28800 / speed` written at `src/ui/tracker/resolve.rs:56-59`, `src/ui/generator/mod.rs:86`, `src/ui/library/presets.rs:69`, `src/ui/operations/execute.rs:331` (documented in `src/model/preset.rs:14`).
- Pitch-class names duplicated in `src/model/chord_symbol.rs:13-15`, `src/ui/library/edit.rs:43-49`, `src/tracker/voice.rs:16-17`.
- **Recommendation:** one `model::note::bpm(speed)` and note-name helper (`note_name`/`pitch_class_name`), used by all sites; keep tracker lowercase serialized spelling explicit or parameterized. State one zero-speed behavior (currently display sites yield 28800, `tracker::bpm` yields 0; validated speeds never zero).

### 11. Python CLI `main()` repeats endpoint/call/`--json` boilerplate — **verified**

- `docs/api/bgmrat_api.py:711-841`: endpoint resolve + `call` + envelope/no-json printing repeated for `op` (`:727-732`), `song`/`patterns`/`pattern` (`:734-763`), `library` (`:778-797`), `generator`/`songs`/`playback`/`settings` (`:799-825`), plus repeated `unreachable` conversion.
- **Recommendation:** one `_run_operation(command, operation, payload, render, json_special_case=None)` helper; renderers stay pure; keep single-file layout and `READ_OPS` literal/drift tests. Preserve `pattern --json` raw-object exception and library validation-before-`--json` ordering.

### 12. Reference docs and operation catalogs (leave alone)

- `src/ui/api/reference*.rs` (~1000 lines of `OperationSpec`), `request_meta.rs:8-191`, `execute.rs:31-317`, `docs/api/README.md`, `assets/omp-skills/bgmrat-api/SKILL.md` overlap by design for different audiences and are drift-tested. Do not table-generate or collapse them; only update descriptions with behavior changes.

---

## Optimization findings (ranked)

### O1. Full song compiled/analyzed multiple times per frame — **verified, highest impact**

- `src/ui/session.rs:22-30`: loop redraws every 16 ms while `App::animating()` (`src/ui/app.rs:315-320`: playback position, transient status, chat run).
- Every draw, on every tab: `App::draw` (`src/ui/app.rs:343-350`) → `shell::draw_status` (`src/ui/shell.rs:101-108`) → `App::status_text` (`src/ui/app.rs:273-275`) → `status::line` (`src/ui/status.rs:64`) → `song_duration::measure_transport` (`song_duration.rs:88-90`) → `measure` → `compile::compile(song)` (`song_duration.rs:54-60`).
- Song page also calls `song_analysis::live_analysis` (`song.rs:85`) → `analyze` (`song_analysis.rs:79-115`) → `measure` again (second compile) + `melody_stats`/warnings per pattern; `pool_rows` recomputes `melody_stats`/`analysis_warning` per pattern per frame (`song/rows.rs:62`); warnings popup calls `live_analysis` again (`song/warnings.rs:80`).
- **Recommendation:** one per-document `LiveAnalysis` cache (duration facts, per-pattern stats/warnings, loop seam) keyed on a document revision counter or invalidated beside `export_summary` (`app.rs:283-287`, `undo.rs:69-70`, `file_ops.rs:83`, batch commit). Expose `loop_seam(song)` separately so Song header doesn't force full analysis/compile. Acceptance: one compile per edit/frame burst (debug counter or benchmark test).

### O2. `apply_ops` makes two unnecessary full-data clones per batch — **verified**

- `batch.rs:45-46` baseline clone + transaction clone; `:154` full builtin library clone; `transaction_app` builds `ApiServer`/`OmpRunner` per batch.
- **Recommendation:** delete `baseline` (compare transaction song to live `app.song` at commit); share builtin via `Arc`/borrow; lightweight operation context instead of full `App` construction. Low risk; batch tests cover rollback and one-snapshot behavior.

### O3. Tracker renders replay arrangement resolution per row — **static scan, hypothesis**

- `src/ui/tracker/render.rs:32-41` calls `resolve::resolve(song, pattern, anchor, step)` for each of 16 steps every frame; `tracker/resolve.rs:66-118` for an anchored pattern replays every arrangement slot's 16 steps up to anchor per rendered row; `effective_timing` (`:51-54`) does another full resolve.
- **Recommendation:** resolve once per render (or incremental per anchor step) and reuse across rows; split timing resolution.

### O4. Tracker grid per-frame formatting/allocation — **static scan, hypothesis**

- `src/ui/tracker/render.rs:42-91`: 16 rows each allocate `Vec<Span<'static>>` (`:42`) and `format!`/`to_string` per lane cell (`:48,50,76,81,86,90`), plus linear `.lanes.iter().find` (`:65-69`).
- **Recommendation:** precompute cells per state change (edit/cursor/pattern change) or use `Span::raw` static buffers; avoid per-cell `String`.

### O5. Song page rows rebuilt with O(slots × patterns) scans per frame — **verified**

- `src/ui/song/rows.rs:45-80` `pool_rows` (pattern name clone, provenance chord-name clone, `analysis_warning(pattern, &melody_stats(pattern))` scan at `:62`, `uses` filter per pattern) and `:97-123` `arrangement_rows` (per-slot `position` linear scan `:102-106`, second `song.pattern` linear `find` at `:107`, `filter().count()` `:108-112`) on every Song draw (`song.rs:77,88`) and key handling (`input.rs:305`).
- Worst case 256 slots/patterns ≈ 65k comparisons per frame.
- **Recommendation:** derive once per document revision (O1 cache) and build `PatternId → index` + use-count maps once.

### O6. Whole-song clone to compile one tracker pattern — **verified**

- `src/ui/operations/app_state_ops.rs:60-62`: `let mut one_bar = song.clone(); one_bar.patterns = vec![pattern.clone()]; ...; compile(&one_bar)`.
- **Recommendation:** `compile_pattern` entry point / one-slot borrowed projection; reuse for playback. Low frequency, low priority.

### O7. Linear library lookups everywhere — **static scan, modest impact**

- `src/model/library.rs:29-74`: `preset`, `chord`, `bass`, `drums`, `rhythm`, `tone`, `instrument`, `instrument_by_key` all `.iter().find`. Called in generation, validation, arrangement rendering, playback resolution, operations.
- **Recommendation:** small `HashMap` id index if library sizes grow, or sorted lookup; preserve first-match semantics for duplicate ids (validation enforces unique ids at `validation/library.rs:14-25`).

### O8. O(bars²) identical-bar dedup compares full `BarData` — **static scan**

- `src/generator/song.rs:158-160`: `data[..bar].iter().position(|other| *other == data[bar])`; worst case 256 bars = ~32k deep comparisons of 16-step `BarData` with lanes/spans.
- **Recommendation:** fingerprint/hash bars into a `HashMap` keyed by canonical fingerprint while preserving exact equality check on hash match (hash + equality fallback) and identical-bar ordering.

### O9. Arrangement validation re-scans patterns — **static scan, save-only**

- `model/validation/song.rs:121-130` `check_arrangement` calls `song.pattern(*id)` per slot; `check_patterns` `:47-53` already builds a `HashSet` of ids and discards it. `:80-82` allocates `format!("{context} step {index}")` per step.
- **Recommendation:** pass the id set into `check_arrangement`. Low priority (save-only).

### O10. Per-frame library label enumeration — **static scan**

- `src/ui/library/view.rs:98-100`: maps all library items through `item_label` into a `Vec<String>` every frame although only `capacity` rows render (`:113-129`). `src/ui/songs.rs:104` similarly builds all `SongRow::cells` per frame.
- **Recommendation:** render visible window only (`.skip(cursor).take(capacity)`) or cache labels per revision.

### O11. Per-frame strip layout rebuild — **verified structure**

- `src/ui/strip.rs:78-116`: every draw allocates 60 `KeyRect` (`:81-83`), clones file/title (`src/ui/app/build.rs:13-16`), `song_name` collects `Vec<char>` then `String` (`strip.rs:317-326`), `drum_labels` collects/sorts instruments with `format!` per instrument each frame (`:335-357`), `MarkerCells::encodings` allocates `Vec` (`:121-126`), and `register_strip_mouse` pushes a mouse entry per cell across up to 3×70 (`app/build.rs:62-76`). `StripLayout` is rebuilt instead of mutated.
- **Recommendation:** cache geometry/labels per document revision; rebuild only mouse entries (or recompute only when layout changes).

### O12. Release profile tuning — **verified absence**

- `Cargo.toml` has no `[profile.release]`; default `codegen-units = 16`, no LTO. `build-release.bat` runs plain `cargo build --release`.
- **Recommendation:** `lto = "thin"`, `codegen-units = 1` (optionally `strip = true`); `panic = "abort"` only if panic behavior acceptable. Tradeoff: longer release build.

### O13. Whole-song clones on edit/undo and library set — **verified**

- `src/ui/undo.rs:19` pushes `song.clone()` per mutation; `:21` `remove(0)` is O(cap) shift. `src/audio/mod.rs:117-119` `set_library` clones the whole library on every open/template/undo/batch/reset.
- **Recommendation:** `VecDeque`/ring for undo; consider `Arc`/COW for embedded library or audio library reference. Lower priority than O1/O2.

---

## Leave alone / already clean

- `src/model/chord_symbol.rs` — single shared decoder already used by Library chords, tracker labels, song info, API output and analysis.
- `src/generator/freeze.rs` — one tokenizer/resolver used by operations/API; duplicate-channel aliases and layout resolution centralized (ADR 0001).
- Shared operation seam: `operations/execute.rs` single dispatch, `summary_recording.rs` origin/summary wrapper, `src/ui/follow_ups.rs` live follow-up map; handlers already delegate via `execute` (song/ops, song/arrangement, regeneration/actions, generator/actions). Do not add a second mutation path.
- `src/ui/screen.rs` registry concept and `mouse.rs` topmost-wins mouse registry — good testable seams; only remove cfg literal/title duplication.
- Operation-name drift guards (`api/tests/reference.rs:139`, `api/tests/cli.rs`, `operations/tests/mod.rs:116`) — keep.
- `operations/validate.rs` — pattern-name validation reuses `TextField` charset so dialogs/API cannot drift.
- `song_duration.rs` + `song_analysis.rs` shared contract — optimize callers/caching, do not fork formulas.
- `docs/api/bgmrat_api.py` single-file design — keep single file; extract helpers inside.

---

## Spec vs no-spec classification

### Needs a spec

**Document-revision cache for duration/analysis/Song rows + `loop_seam`** (O1/O5, also O3/O11 if cross-frame)
- Why: stateful cache; wrong invalidation shows stale transport duration/warnings and silently changes API read results.
- Spec must pin: which reads share the cache (GUI + API `get_song_duration`/`analyze_song`), every invalidation trigger (edit, undo/redo, batch commit, file open/replacement, API document ops, play-range/looping/playback changes), `loop_seam` fast-path contract, and measurable acceptance (one compile per edit, not per frame).

### Short design spec or ADR note recommended

**Generator/preset validation reuse** (KISS #1)
- Why: validation error text is observable at operation/API boundary; acceptance/rejection stays same but one test pins old wording.
- Decision: preserve current message via adapter vs adopt model `ValidationError` text (update `generate_stored_block_tests.rs:67`).

**`GeneratorForm` canonical state + shared preset conversion** (KISS #7)
- Why: medium-risk refactor across render/cycle/actions; silent field loss is the failure mode.
- Decision: embed `SongGenerator`/`GeneratorParams`; overlay-only fields boundary (`pattern_chord`, `pattern_entry`, `keep_notes`); `preset: None` on edit and clamping preserved.

**Batch transaction cleanup** (KISS #5 / O2/O6)
- Why: touches rollback atomicity, single-snapshot, warning replay order, follow-up semantics; new `App` constructor/operation context is a seam future features will use.
- Decision: transaction invariants, live fields operations may read, warning replay order. A detailed ticket with existing tests can substitute if scope stays tight.

### No spec needed — direct tickets with existing tests as guardrails

- Screen registry dedupe (KISS #3).
- API field helper + layout decoder consolidation (KISS #4; preserve strict override parser and null semantics).
- Regeneration freeze `[bool; 10]` + row-index mapping (KISS #6; token order pinned).
- Play-range wrapper helper (KISS #9; preserve dirty-on-noop carve-out).
- Shared `bpm()`/note-name helpers (KISS #10; state one explicit zero-speed rule).
- Chord-ops `commit_chord_change` helper (KISS #8; preserve repeat no-snapshot carve-out).
- Python CLI `_run_operation` helper (KISS #11; preserve `pattern --json` raw-object exception and validation ordering; keep `READ_OPS` drift tests).
- `active_overlay()` centralization (KISS #2; precedence order pinned by input tests).
- Tracker resolve-once per render + cell precompute (O3/O4; no spec if scoped to one render pass, spec only if caching across frames).
- `compile_pattern`/one-slot projection (O6).
- Library id index (O7; mirror first-match semantics).
- Bar-dedup fingerprint (O8; hash + equality equivalent to `BarData` equality).
- Arrangement validation set reuse (O9).
- Library visible-window rendering / row caching (O10; O11 geometry cache).
- Undo ring buffer / library sharing (O13).
- `[profile.release]` tuning (O12).

---

## Suggested sequencing

### Spec
1. Live-analysis/duration/rows cache + `loop_seam` (O1/O5).

### Direct tickets — Bundle A (mechanical KISS, zero/low risk)
1. Screen registry dedupe (KISS #3).
2. API field helpers + layout parser consolidation (KISS #4).
3. Freeze array + row-index mapping (KISS #6).
4. Play-range wrapper helper (KISS #9).
5. Shared `bpm()` + note-name helpers (KISS #10).
6. Chord-ops commit helper (KISS #8).
7. Python `_run_operation` helper (KISS #11).

### Short design spec / ADR note
1. Validation reuse (KISS #1) — error-text decision.
2. `GeneratorForm` unification (KISS #7).
3. Batch transaction cleanup (KISS #5 / O2) — or detailed ticket if scope kept tight.

### Direct tickets — Bundle B (perf + remaining KISS)
1. `active_overlay()` centralization (KISS #2).
2. Tracker resolve-once + cell precompute (O3/O4).
3. Song rows use cached analysis + index maps (O5, after cache spec).
4. `compile_pattern` (O6).
5. Library id index (O7).
6. Bar-dedup fingerprint (O8).
7. Arrangement validation set reuse (O9).
8. Library visible window + strip layout cache (O10/O11).
9. Undo ring + library sharing (O13).
10. Release profile tuning (O12).

Keep each bundle behavior-preserving and independently green: `cargo fmt --check`, full `cargo test`, unchanged Python CLI suite (`python -B -m unittest discover -s docs/api/tests -t docs/api/tests`).

---

## Implementation results (2026-12-18, HEAD `20823e9`)

All no-spec changes below are committed on local `main` (not pushed). Worker reports were verified by reading the changed files; final checks ran after the last edit (`20823e9`).

### Completed

| Finding | Commit(s) | Outcome / notes |
|---|---|---|
| KISS #2 `active_overlay()` | `763118f` | Added `ActiveOverlay` + `App::active_overlay()`; `current_screen`, both key dispatch paths, `chat_owns_input` and `overlay_owns_input` share it. Precedence and layered tracker/regeneration storage preserved. |
| KISS #3 screen registry dedupe | `3b52f55` | One `COMMON_SCREENS` base plus cfg-Windows Chat insertion; tab entries derive title/screen from `Tab::label`/`Tab::screen`. |
| KISS #4 API field/layout helper consolidation | `7963b65` | Shared `optional_u16`/`optional_u32`/`required_u16`/`parse_object`/layout helpers in `fields.rs`; regeneration strict layout retained as explicit `strict_layout_value`; null and error semantics preserved. |
| KISS #6 regeneration freeze table | `de470f3` | Six booleans + channel array replaced by `freeze: [bool; FREEZE_ROWS]` and `Row::freeze_index()`; token order/display preserved; tests updated. |
| KISS #8 chord-ops commit helper | `466ba08` | All eight chord ops routed through `commit_chord_change(..., SnapshotMode)`; repeat-row no-snapshot carve-out and output fields preserved. |
| KISS #9 play-range wrapper | `e01f29d`, `5f28354` | Single `execute_manual_play_range` helper; `5f28354` fixes verification finding so empty-arrangement early return applies only to manual SetPlayRange, preserving reset's dirty-on-noop. |
| KISS #10 shared BPM/note helpers | `d3d9e23`, `28b15ec` | `model::note::{bpm, pitch_class_name, note_name, lowercase_pitch_class_name}` reused across tracker, generator, presets, execute, chord symbol, library edit, tracker voice. Zero-speed rule unified as `bpm(0) == 0`; only non-test observable edge: display for an invalid zero speed changed from `28800` to `0` (validated speeds are never zero; API `bpm == 0` test passes). |
| KISS #11 Python CLI helper | `c6dfe7f` | `_run_operation` + `_READ_OPERATION_BY_COMMAND` centralize endpoint/call/`--json`/error handling; `READ_OPS` literal and AST drift test kept; `pattern --json` raw-object exception and library validation-before-json preserved. |
| O3/O4 tracker render perf | `39aca63`, `52903d7`, `23d2aa5` | `resolve_rows` shares one arrangement replay per render, `effective_timing` replays timing only, lanes indexed `[Option<ResolvedLane>; 5]`, `Lane` index O(1), preallocated vectors, static digit/padded/note string reuse via `Cow`. Dead `MarkerCells::note` removed after encodings inlined direct indexing. |
| O6 single-pattern compile | `9054f50` | `compile_pattern(song, pattern)` + shared `compile_slots`; tracker playback no longer clones the whole `Song`/library. |
| O8 bar-dedup fingerprint | `a641c00` | `BarData` and supporting model types derive `Hash`; `HashMap<u64, Vec<usize>>` narrows candidates, exact `BarData` equality still decides, first matching twin order/provenance/generation output preserved. |
| O9 arrangement validation | `273e30e` | `check_patterns` returns its `HashSet<PatternId>`; `check_arrangement` uses membership lookup. Validation order/errors preserved. |
| O10/O11 library/songs/strip | `8136524`, `58c8649`, `23d2aa5` | Visible-window label construction for library and song rows; strip `song_name` avoids `Vec<char>`, drum labels skip sort when already ordered, `key_at` O(1) mapping, cached row actions per row shape, `put_char` stack buffer avoids `to_string` per glyph. Cross-frame `StripLayout` geometry cache intentionally not added (invalidation spans geometry/octave/title/instruments/step/cursor). |
| O12 release profile | `6d94952` | Added `[profile.release] lto = "thin"`, `codegen-units = 1`; release build verified green. |
| O13 undo ring + audio library subset | `552b913`, `20823e9` | `App.undo` switched to `VecDeque` (pop_front eviction); audio `set_library` stores only cloned `tones` + `instruments` via `audition_library()` instead of deep-cloning all seven library families (verified audio preview only resolves those two). Test `set_library_keeps_only_audition_families` added. |

### Deferred / skipped with evidence

- **Library id index (O7) — skipped, needs wider design.** Investigation found only 2 `Library` struct literals, but public `Vec` fields permit 54 direct mutation sites across 19 files plus 77 whole-vector assignments (`src/generator/tests/song.rs:214-217` is a concrete stale-cache witness via `tones.retain`/`tones[0].id =`). Any eager/serde/lazy cache would go stale without hooks; rebuilding an index per lookup is more work than the current linear scan. A safe index requires masking public fields behind accessors / a document-revision invalidation contract (spec territory).
- **Cross-frame `StripLayout` geometry cache (part of O11)** — skipped: too many invalidation inputs; local per-frame allocation/hit reductions were implemented instead.
- **Deeper audio library sharing (part of O13)** — implemented as audition-subset cloning only; `Arc`/COW sharing of the song library was not attempted. If future audio features need another library family, `audition_library()` must be extended.
- **Spec-required items not started:** live-analysis/duration/Song-row cache + `loop_seam` (O1/O5; includes row index maps), generator/preset validation reuse (KISS #1), `GeneratorForm` unification (KISS #7), batch transaction cleanup (KISS #5 / O2).

### Release build environment finding

Adding `[profile.release]` caused `pyxel-core`'s build script to re-run. On this Windows session its SDL2 tar extraction fails on symlink entries (`android-project-ant/src`, `tar 0.4.46` calls `symlink_file`) because the process lacks `SeCreateSymbolicLinkPrivilege`; this is a pre-existing fresh-build issue in the dependency, not caused by the profile settings. The local cache was repaired by copying the already-extracted `SDL2-2.32.10` tree from `target/debug/build/pyxel-core-37408b9eb8683a7c/out` to `target/release/build/pyxel-core-d0c9bea131522377/out`, after which `cargo build --release` succeeded warning-free. A fresh clean release build on Windows still requires an elevated shell or Windows Developer Mode (or a pyxel-core patch).

### Final verification (after last edit, `20823e9`)

- `cargo fmt --check`: clean (exit 0).
- `cargo test`: lib **1213 passed, 0 failed, 3 ignored**; `tests/end_to_end.rs` **2 passed**; doc-tests 0.
- `python -B -m unittest discover -s docs/api/tests -t docs/api/tests`: **Ran 90 tests, OK**.
- `cargo build --release`: exit 0, warning-free; `target/release/bgmrat.exe` 7,473,152 bytes (not copied externally; `build-release.bat` not run).
- `git status --short`: only pre-existing untracked `.scratch/8bit-bgm-rat/tmp/` and this untracked `kiss-optimization-info.md`; all code/doc changes committed locally.
