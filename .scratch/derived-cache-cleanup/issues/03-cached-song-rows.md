# 03: Cached Song rows with pattern index and use-count maps

**What to build:** The Song page's pool and arrangement table rows are derived once per document revision through the shared derived cache instead of being rebuilt and rescanned on every draw and key handling. The cached rows reuse the cached per-pattern analysis/warnings for warning markers and compute pattern-id lookup, arrangement destination lookup, and pattern use counts once per revision. Column values, ordering, provenance labels, layout labels, use counts, warning markers, and selection behavior stay identical; every document change refreshes the rows.

**Blocked by:** 01: Revision cache for shared duration; 02: Compile-free loop seam and cached full song analysis

**Status:** resolved

- [x] Song pool rows and arrangement rows are derived once per revision in the shared cache, reusing cached per-pattern analysis/warnings for pool warning markers. Column values, ordering, provenance chord/name cells, layout labels, use counts, missing-pattern handling, and warning markers match freshly computed rows.
- [x] Pattern-id lookup, arrangement destination lookup, and pattern use counts are computed once per revision via index/count maps rather than per-slot linear scans or per-frame filters. Duplicate or unknown arrangement references behave exactly as before.
- [x] Song page draw and key-handling paths read the cached rows instead of rebuilding rows or rescanning patterns; constant redraws, cursor movement, scrolling, selection changes, and tab switches add no compiles and no row derivation work.
- [x] Every invalidation trigger refreshes pool and arrangement rows on the next draw/key handling (song/pattern/arrangement/metadata/generator/library edits, undo/redo, open/replace, new song, applying a library template, batch commit, API document mutations). No stale row content survives a real change.
- [x] Tests exercise the Song page through the existing GUI frame/input seam and compare cached row outputs against freshly computed rows at each revision; direct-mutation fixtures bump the revision through the production edit hook or perform a real operation; no test-only cache bypass exists in production code.
- [x] Cached row rendering and key handling preserve existing behavior tests (selection repair, focus, scrolling, arrangement/pool actions, warning markers) and no duplicate data source is introduced.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.
