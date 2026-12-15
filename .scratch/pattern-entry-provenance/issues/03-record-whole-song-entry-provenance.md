# 03: Record whole-song pattern entry provenance

**What to build:** Generate song records, on each pattern it creates, the distinct progression entries contributing to the bar that created that pattern, sorted ascending; a bar spanning multiple entries stores all of them. Repeat bars and identical-bar sharing reuse the pattern created by the earlier bar and keep only the creating bar's entry list — never a union of entries from later bars that merely reference the pattern. For a fresh default 8-bar song with the default progression, the pool holds six patterns with ids 0 through 5, created by bars 0, 1, 2, 3, 6 and 7, with stored entries [0], [1], [2], [3], [6] and [7, 8] respectively; the arrangement's pattern ids for bars 0 through 7 are [0, 1, 2, 3, 0, 1, 4, 5]; and the Pattern info popup shows entry 1, entry 2, entry 3, entry 4, entry 7, and entries 8, 9 for those patterns. Generation notes, spans, and sharing decisions are otherwise unchanged.

**Blocked by:** 02 (Store and show entry provenance for generated patterns).

**Status:** done

- [x] Generate song stores on each created pattern the distinct progression entries contributing to its creating bar, sorted ascending.
- [x] A bar spanning multiple progression entries stores all of those entries on the pattern it creates.
- [x] A repeat bar reusing its source pattern leaves that pattern's entries as the creating bar's list only, with no union from referencing bars.
- [x] Identical-bar sharing keeps only the creating bar's entry list on the shared pattern, with no union from referencing bars.
- [x] A fresh default 8-bar song with the default progression pools six patterns, ids 0 through 5, created by bars 0, 1, 2, 3, 6 and 7, carrying stored entries [0], [1], [2], [3], [6] and [7, 8] respectively.
- [x] The arrangement pattern ids per bar 0 through 7 for that fresh song are [0, 1, 2, 3, 0, 1, 4, 5].
- [x] The Pattern info popup for that fresh song shows entry 1, entry 2, entry 3, entry 4, and entry 7 for the single-entry patterns and entries 8, 9 for the last bar's pattern, and never reports all-unknown for a fresh song.
- [x] Repeat-bar provenance is tested at the existing App-level seam, using its existing helpers.
- [x] The existing generator split unit test is extended with a provenance assertion for identical-bar sharing, as the sole allowed lower-level exception; no other new lower-level tests are added.
- [x] Generation notes, chord spans, and sharing decisions are otherwise unchanged by recording provenance.
