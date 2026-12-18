# 04: Regeneration overlay: pool pattern target

**What to build:** A full-screen, keyboard-only Regeneration overlay opened from the Song tab pattern pool (`r` or the Regenerate action button) for the selected pool pattern. It exposes the full R9 regeneration surface: optional explicit numeric seed and keep-seed row (keep-seed active only while seed is blank), all operation override fields with an `unchanged` sentinel first and cycle/reset controls, freeze toggles for named lanes/timing/channels 1–4, explicit `Preview candidate`/`Commit regeneration`/`Close` action rows, inline validation errors, and a candidate result block. Preview is dry-run with no side effects; commit uses the existing pattern-regeneration operation, keeps the overlay open with a result block, and takes one snapshot/marks dirty/stops playback exactly as the operation does. Target title and all labels/keymap/result text follow the spec.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Song tab pool focus `r` and the Regenerate action button (clickable via existing mouse action) open the overlay with title `Regeneration — pattern {pattern_id} ({name})`; `Esc`/Close returns to the prior screen/selection with no song side effects; overlay owns content input while open.
- [x] Keymap works as specified: Up/Down move with auto-scroll; Left/Right cycle rows including `unchanged`; Enter toggles booleans/freeze rows and executes selected action rows; seed digits append; Backspace removes last seed digit/clears to blank; Delete clears seed; Backspace/Delete resets override rows or unselects freeze rows; Esc closes; editing clears inline errors and prior result block.
- [x] Seed/keep-seed mapping is verified: blank seed renders `(blank)` and sends `seed: None` with keep-seed off/on; explicit seed disables keep-seed (rendered `(seed set)`) and sends `seed: Some(value), keep_seed: false`; overflow shows inline error leaving prior value; clearing returns to blank behavior; no conflicting seed+keep-seed request is emitted.
- [x] All twelve override rows (bass, drums, bass quantize, melody tone, sub tone, lowest note, density, use-16ths, transpose, layout, bass row, drums row) start `unchanged`, cycle through existing generator-form domains, and send only explicitly set fields; layout display uses existing text.
- [x] Freeze rows `freeze melody`/`bass`/`sub`/`drums`/`reverb`/`timing`/`channel 1`–`4` toggle `[x]`/`[ ]` and send tokens in row order; alias/duplicate/validation errors show inline and change nothing.
- [x] `Preview candidate` renders result block `Preview — seed {seed}` with pinned melody onsets/pitches and bass/sub/drum onsets lines and `warnings: ...`; no snapshot/dirty/playback change and retained generation warnings are untouched.
- [x] `Commit regeneration` keeps the overlay open showing `Committed — {summary}` plus candidate stat/warning lines; success takes one snapshot, marks dirty, and applies playback-stop per existing operation; validation refusal changes nothing and takes no snapshot; pool selection remains on the regenerated pattern.
- [x] Behavior tests use the existing GUI render/interaction seam and operation semantics; no duplicate duration/warning/chord/freeze/override-validation math; Help and README Regeneration overlay notes are updated.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.

## Answer — evidence

**Implemented**
- New `src/ui/regeneration/` overlay: `mod.rs` (state/key handling/open/close/draw dispatch), `form/{mod,rows,cycle,display}.rs` (request fields, row catalog, cycle/reset, display text, seed/keep-seed request mapping, override/freeze request mapping), `state.rs` (cursor/error/result block), `render.rs` (scrolled keyboard form + inline error/result footer), `actions.rs` (shared preview/commit execution).
- Song page wiring: pool focus `r` and the new `Regenerate` pool action button open the overlay on the selected pool pattern; `Screen::Regeneration` registry entry and `App.regeneration` state; input ownership prioritization in `src/ui/input.rs` (overlay owns content input; tracker/generator shortcuts inert); document replacement clears the overlay; Song action bar labels/commands updated.
- Help topics and README document the Regeneration overlay, keymap, seed/keep-seed mapping, override sentinel/domains, freeze toggles, preview/commit result blocks and close behavior. Help tests updated for the new topic.
- Behavior tests added at the existing GUI render/interaction seam: `regeneration_overlay.rs`, `regeneration_keymap.rs`, `regeneration_mapping.rs`, `regeneration_actions.rs`, `regeneration_feedback.rs`, plus form/state unit tests for request mapping and formatting.

**Checks after last edit**
- `cargo fmt --check`: clean (`FMT_OK`).
- `cargo test`: lib `1192 passed; 0 failed; 3 ignored`, end-to-end `2 passed`, doc-tests `0 passed`.
- `python -B -m unittest discover -s docs/api/tests -t docs/api/tests`: `Ran 90 tests ... OK`.

**Acceptance**
Every acceptance box above is checked. Tests cover open/close/title/selection/input ownership, full keymap with auto-scroll and feedback clearing, seed/keep-seed mapping and overflow, all twelve override rows unchanged-first/cycle/reset/only-explicit-fields, freeze toggle/order/duplicate-validation error atomicity, preview pinned lines/side-effect freedom/retained warnings untouched, commit open/summary/candidate lines/single snapshot/dirty/stop-rules/identical-result snapshot/pool selection, validation refusal atomicity, and stale-target refusal after undo.

**Review verdicts (independent reviewer sub-agents over `d40628f...HEAD` plus `2cc3f91cce`)**
- Standards: **pass after fix** — 1 major finding fixed: `append_seed_digit` returned `Result<(), ()>` and left the key handler to rebuild the overflow message; now returns a typed `SeedOverflow` error whose `Display` owns the message (`2cc3f91cce`). Minor judgement-call findings left as-is: freeze/override row variants are enumerated in the row catalog, cycle, display and token builders; `RegenerationForm` mirrors the `RegenOverrides` fields; test helper duplication across the regeneration test files.
- Spec: **pass** — no blocker or major functional defects; ticket-04 scope only, no measurable ticket 05/06 behavior, existing operation semantics correct. Minor findings: fixed the Help freeze label wording to the pinned `freeze melody, freeze bass, ... freeze channel 1-4` labels and removed a future-scope comment (`2cc3f91cce`); kept the pure form/state unit tests as extra coverage alongside the GUI render/interaction behavior tests.

**Final checks after review fix (`2cc3f91cce`)**
- `cargo fmt --check`: clean (`FMT_OK`).
- `cargo test`: lib `1192 passed; 0 failed; 3 ignored`, end-to-end `2 passed`, doc-tests `0 passed`.
- `python -B -m unittest discover -s docs/api/tests -t docs/api/tests`: `Ran 90 tests ... OK`.
