# 06: Tracker regeneration overlay and retained settings

**What to build:** Tracker `Ctrl+E` opens the Regeneration overlay for the current pattern, prefilled from that pattern's retained settings. While the overlay is open it owns content input (Tracker `Ctrl+R`/`Ctrl+Shift+R`/`Ctrl+E` are inert). Closing the overlay (Close or Esc; commit keeps it open) stores the current form values—optional explicit seed, keep-seed state for blank seed, explicitly set overrides, freeze selection; not dry-run/preview—in memory under the overlay's original pattern id only while the Tracker is still open on that same id. Retained settings are keyed to the current tracker pattern id, survive repeated quick regenerations/previews/commits/ordinary edits/undo while on that same pattern, and clear when the Tracker closes, another pattern opens, an undo/redo clamp changes the tracker pattern id, or the song is replaced/loaded/closed (including API document replacement). Tracker `Ctrl+R`/`Ctrl+Shift+R` reuse the retained config; explicit retained seed is honored by both (`seed: Some, keep_seed: false`), blank seed keeps next-seed (`keep_seed: false`) vs keep-current (`keep_seed: true`). Generator-overlay shortcuts stay unchanged; Song-tab overlays stay fresh.

**Blocked by:** 03 — Song warnings surface and latest-generation lifecycle; 04 — Regeneration overlay: pool pattern target

**Status:** done

- [x] Tracker `Ctrl+E` opens the overlay for the current pattern with correct title, default form on first open, and prefilled retained form on later opens; while open, Tracker `Ctrl+R`/`Ctrl+Shift+R`/`Ctrl+E` do nothing.
- [x] Commit via Tracker overlay keeps the overlay open with result block and updates the song per operation; Close/Esc stores current form values only under the original pattern id while the Tracker is still open on that id; if clamp/undo/close moved off that id, values are discarded rather than written to a new pattern.
- [x] Reopening from the same tracker pattern prefills seed/keep-seed/overrides/freeze; Song-tab overlays always start fresh and never write Tracker retained state.
- [x] Tracker `Ctrl+R`/`Ctrl+Shift+R` apply retained overrides and freeze; explicit retained seed is sent by both with `keep_seed: false`; blank seed sends `Ctrl+R` keep-seed false / `Ctrl+Shift+R` keep-seed true; preview/dry-run is not retained as quick mode.
- [x] Retained settings remain across repeated quick regenerations/previews/commits and ordinary edits/undo while the same pattern stays open; they clear on Tracker close, opening another pattern, undo/redo clamp changing the pattern id, and UI/API song replacement/open/new/close.
- [x] Warning-bearing Tracker commits feed the centralized latest-generation warning lifecycle from ticket 03; Generator-overlay `Ctrl+R`/`Ctrl+Shift+R`/`Ctrl+B` behavior remains unchanged.
- [x] Tests cover retention/prefill/clearing, overlay input ownership, quick-key seed/keep-seed semantics, stale exact-id discard, and Song-overlay freshness through the existing GUI render/interaction and operation seams; Tracker Help and README notes are updated.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.

## Answer

Implemented ticket 06 on top of `a5a1ff3`.

### Changes
- `src/ui/regeneration/tracker.rs` (new) owns Tracker integration: `Ctrl+E` opens the fixed pattern target prefilled from a retained form only on an exact pattern-id match; `close` stores the form only when the overlay originated from the Tracker and the Tracker still holds the original pattern id (otherwise discards); `quick_request` maps retained overrides/freeze and the explicit-seed vs blank-seed keep-seed semantics onto `RegeneratePattern` with `dry_run: false`.
- `src/ui/regeneration/{mod.rs,state.rs}` add `RegenerationOrigin` (Song/Tracker), `RetainedRegeneration { pattern_id, form }`, and route close through the tracker storage helper.
- `src/ui/app.rs` holds `tracker_regeneration: Option<RetainedRegeneration>`; `src/ui/tracker/{mod.rs,grid.rs}` clear it on open/close and wire Tracker `Ctrl+E` and `Ctrl+R`/`Ctrl+Shift+R`.
- `src/ui/pattern_actions.rs` routes Tracker quick regeneration through the shared request mapping; Generator paths unchanged.
- `src/ui/undo.rs` drops retained settings when undo/redo clamps the Tracker to a different pattern id; `src/ui/warnings.rs` clears them in `clear_for_replacement` alongside latest-generation warnings (UI and API document replacement). `src/ui/operations/batch.rs` keeps the transaction app inert for retained state.
- Help topics (`help_topics_overlays.rs`, `help_topics_regeneration.rs`) and `README.md` document Tracker `Ctrl+E`, retained settings, quick-key semantics and clearing.
- Tests: `src/ui/app/tests/regeneration_tracker.rs` (prefill/Close action/keep-seed/override/freeze, input ownership, commit + warning lifecycle, preview-not-retained and quick-key seed/keep-seed semantics) and `src/ui/app/tests/regeneration_tracker_lifecycle.rs` (survival across quick regens/edits/undo, stale exact-id discard under undo clamp, clearing on close/another pattern/UI and API replacement). Updated `help.rs` pinned keymap line count and the two `regen_playback.rs` callers of the replaced wrapper.

### Checks (after the last edit)
- `cargo fmt --check`: pass.
- `cargo test`: 1212 passed, 0 failed, 3 ignored (lib); 2 passed (remaining binaries); 0 failed.
- `python -B -m unittest discover -s docs/api/tests -t docs/api/tests`: 90 tests, OK.

### Code review
Two parallel read-only reviewer sub-agents over `a5a1ff3...HEAD` (Standards + Spec).

- **Standards verdict:** PASS WITH MINORS, no blockers. Fixed the actionable minors: replaced the direct `tracker.pattern_id` mutation test with a public undo-clamp seam, added keep-seed prefill and preview-not-retained coverage, split the test file by behavior family (327 + 183 lines), imported `RetainedRegeneration` instead of a fully-qualified field type, centralized retained→request mapping in `regeneration/tracker.rs`, and updated the warnings module doc. Remaining judgement notes: shared test `frame_lines` helper duplication and defensive double-clear in `undo.rs` (harmless).
- **Spec verdict:** PASS WITH MINORS, no blockers. Every acceptance box traced to implementation and tests; no scope creep; the only observations (test file size, direct pattern-id mutation) were fixed as above.

### Residual risk
- A non-warning-bearing API `GenerateSong`/song edit while a Tracker is open leaves retained settings keyed to the pattern id until the Tracker closes or the song is replaced; this matches the spec's enumerated clearing hooks.
- No format/API/CLI persistence changes; Generator overlay shortcuts untouched.
