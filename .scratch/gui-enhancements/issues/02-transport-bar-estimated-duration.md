# 02: Transport bar estimated duration

**What to build:** The global status/transport line shows the estimated play-range duration beside the existing BPM as `~m:ss`, sourced from the shared duration estimator for the open song's current play range (including per-step timing overrides). The value updates after song edits, undo/redo restores, and UI/API document replacements. It is omitted whenever duration measurement fails (no open song, empty arrangement, invalid play range, compile failure). Existing status-line BPM/slot/step/audio/message behavior and the Song page header are unchanged; the status line is the only duration surface.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] With a valid arrangement, the status row shows the rounded `~m:ss` duration beside the existing BPM, matching the shared duration facts (for example 20.0 s → `~0:20`); a timing override changes the displayed duration to match the shared estimator.
  Evidence: `valid_arrangement_shows_rounded_duration_beside_the_existing_bpm` (2.0 s slots → `~0:02` beside `BPM 120`), `a_timing_override_changes_the_displayed_duration` (step-0 speed 120 → `~0:01`, no stale `~0:02`).
- [x] Formatting uses nearest-whole-second rounding with exact halves rounded up, seconds zero-padded, and total minutes that may exceed 59 (no hour field); tests cover whole, fractional/half-second, and >59-minute values.
  Evidence: `format_transport` rounds seconds with `f64::round` (halves up for these positive durations); status.rs unit tests `whole_seconds_format_without_fraction`, `fractional_seconds_round_to_the_nearest_whole_second_with_halves_up` (19.5→`~0:20`, 19.49→`~0:19`), `seconds_carry_and_minutes_exceed_fifty_nine_without_an_hour_field` (65.0→`~1:05`, 3600→`~60:00`, 3661.25→`~61:01`).
- [x] Duration segment is omitted for no open song, empty arrangement, invalid play range, and song compile failure; no error text or fabricated `0:00` appears.
  Evidence: `measure_transport` is `song.as_ref().and_then(|song| measure(song).ok())` and the status line renders the segment only on `Some`; tests `no_open_song_omits_the_duration_segment`, `empty_arrangement_omits_the_duration_segment`, `invalid_play_range_omits_the_duration_segment`, `compile_failure_omits_the_duration_segment`.
- [x] Existing BPM/slot/step/audio/transient-message rendering and transport behavior remain unchanged under their existing assertions.
  Evidence: full `cargo test` green (1161 passed); the status tests assert `BPM`, `slot 0`, `step 0`, `audio ready` before the new segment; `shell_render.rs` and `effective_tempo.rs` untouched and green.
- [x] Displayed duration refreshes after arrangement/play-range/tempo/timing edits, undo/redo restore, and UI/API song replacement; stale cached duration does not survive those hooks; playback position/selection changes alone do not alter the estimate.
  Evidence: measurement is computed per render from the live song through the shared estimator — no cache to go stale; tests `the_display_refreshes_after_play_range_and_tempo_edits`, `undo_restore_refreshes_the_display`, `api_song_replacement_refreshes_the_display`, `playback_position_and_selection_changes_do_not_alter_the_estimate`.
- [x] Behavior tests use the existing GUI render/interaction seam and shared duration facts; no duplicate duration math is introduced; Help and README status/Song notes are updated.
  Evidence: tests drive `draw`/`row_text` over the app; display flows through `song_duration::measure`/`format_transport` only; Help Song topic gained a `status` entry and README's status-line paragraph documents the `~m:ss` segment, rounding, refresh hooks and omission rule.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.
  Evidence: `cargo fmt --check` clean; `cargo test` 1161 passed, 0 failed, 3 ignored; `python -B -m unittest discover -s docs/api/tests -t docs/api/tests` 90 passed.

## Answer

Committed in two steps: `af9e5fa` (`feat(status): show the estimated play-range duration as ~m:ss on the transport line` — README.md, src/ui/app.rs, src/ui/app/tests/help.rs, src/ui/help.rs, src/ui/operations/song_duration.rs, src/ui/shell.rs, src/ui/status.rs) and `3c0152d` (`test(status): transport-duration GUI-seam and formatter tests` — src/ui/app/tests/status_duration.rs, remaining formatted status.rs lines).

- `src/ui/operations/song_duration.rs`: added `measure_transport(app)` — the shared `measure()` for the open song, `None` on any failure — and `format_transport(facts)` producing `~m:ss` with total minutes (no hour field), zero-padded seconds and halves-up rounding. No duplicate duration math: both wrap the existing shared estimator the API duration read reports.
- `src/ui/status.rs`: `line()` appends the duration segment beside the existing `BPM/slot/step` fields when a measurement exists; `draw_status`/`status_text` take `&mut App` for that measurement. Measurement happens per render (no cached field), so edits, undo/redo restores and document replacements refresh it by construction and nothing can go stale.
- Song page header, BPM/slot/step/audio/transient-message rendering unchanged; the status line is the only duration surface (test asserts the header stays BPM-only).
- Help (`src/ui/help.rs` Song topic `status` entry) and README status-line paragraph updated.
- Checks after the last edit: `cargo fmt --check` clean; `cargo test` 1161 passed, 0 failed, 3 ignored; `python -B -m unittest discover -s docs/api/tests -t docs/api/tests` 90 passed.
- Code review (skill://code-review, two parallel read-only reviewer sub-agents over `d907f33...HEAD`):
  - **Standards — APPROVE** (no hard violations, no blocker/major findings; four P3 judgement calls). Findings 1, 2 and 4 fixed in `becd0bc`: the copied `None` sentence dropped from `format_transport`'s doc; the needless `&mut App` threading reverted (`measure_transport`, `status::line`, `status_text`, `draw_status` all take `&App`/`&self` again); `format_transport` now takes `estimated_seconds: f64` instead of the data-clump struct and the formatter tests dropped the fabricated 11-field facts helper. Finding 3 (per-render `compile` cost, confidence 0.6) left as-is: the ticket documents per-render measurement, and the spec's cache-invalidation language is conditional ("If cached…"), so memoizing would add hook coupling the spec only requires for a cache.
  - **Spec — APPROVE** ("correct", confidence 0.88): all ticket requirements implemented and match the pinned spec cases; the no-cache per-render design judged an acceptable satisfaction of the refresh/no-stale requirement; formatter unit tests on the new shared `format_transport` helper judged acceptable per the "new shared summary helper" allowance; no scope creep beyond the forced `&mut` knock-ons (since reverted) and the Help line-count pin updates; omission paths, unchanged status fields and the single-surface rule all verified.
  - Re-checks after the fix commit: `cargo fmt --check` clean; `cargo test` 1161 passed, 0 failed, 3 ignored; Python CLI suite 90 passed.
