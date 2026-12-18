# 02: Compile-free loop seam and cached full song analysis

**What to build:** The loop-seam finding becomes its own pure compile-free calculation using only looping, the valid play range, and the boundary patterns' first and last chord spans. The GUI Song header reads it without forcing full analysis, and `analyze_song` reports the same finding inside its existing full-analysis result. The full song analysis is lazily cached per document revision and consumes the shared duration outcome so `analyze_song` and `get_song_duration` agree and share one compile. The Song header seam notice, the warnings popup, and the API `analyze_song` read refresh on every invalidation trigger; compile failures are cached and reported consistently.

**Blocked by:** 01: Revision cache for shared duration

**Status:** resolved

- [x] The loop seam is a pure function depending only on looping, the valid play range, and the boundary patterns' first/last chord spans; it invokes no duration measurement or song compile. The Song header reads it without forcing full analysis, `analyze_song` includes it inside its existing full-analysis result, and both produce identical seam findings.
- [x] The full song analysis is a lazy part of the app-owned revision cache and uses the shared cached duration outcome. `analyze_song` and `get_song_duration` share the same duration facts for a revision; repeated reads and renders across both add at most one full-song compile per revision.
- [x] Song header seam notice and warnings popup read the cached analysis/seam and refresh after every invalidation trigger (edits, play-range/looping changes, undo/redo, file open/replace, new song, applying a library template, batch commit, API document mutations). Runtime-only state changes add no compiles.
- [x] A Song page frame displaying a seam warning totals at most one compile, proving the seam adds none beyond the shared duration measurement. Unmeasurable songs keep existing `null` duration behavior; compile failures are cached so repeated frames/reads add no further compiles, and GUI and API report the same omission/failure outcome.
- [x] The `analyze_song` result structure, fields, ordering, side-effect freedom, and values are unchanged. Tests compare cached analysis/seam against freshly computed results at each revision and are scoped to derived-fact consumers (avoiding/resetting around export summary, playback start, export write, audition preview, and tracker pattern compilation).
- [x] Direct-mutation test fixtures touching warnings/analysis bump the revision through the production edit hook or perform a real operation; no test-only cache bypass exists in production code.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.
