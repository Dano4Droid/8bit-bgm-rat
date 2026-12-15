# 02: Store and show entry provenance for generated patterns

**What to build:** A generated pattern's existing generator provenance now carries the originating progression entries as a stored list — zero-based progression entry indices, sorted ascending and deduplicated, where an empty list means unknown. On disk the list defaults to empty when absent and is omitted entirely when empty, with no format version bump. Generate pattern stores exactly the entry selected in the Generator form. Regenerate, Regenerate same seed, and Rebuild accompaniment preserve the previous pattern's entries in the fresh origin, and saving and reloading a song round-trips them. The Pattern info popup shows, immediately after the progression line for generated patterns, `entry <n>` for one stored entry and `entries <n>, <m>` for several (1-based, ascending, comma-and-space separated, with no suffix), and shows `entry unknown` when the list is empty, the origin progression cannot be resolved, or any stored index is out of range. Hand-made patterns keep their existing line and get no entry line. The existing display-only inference — code, tests, and documentation wording — is removed outright, with no inference fallback.

**Blocked by:** 01 (Lock chord progression edits while patterns exist).

**Status:** done

- [x] Generator provenance carries an entries list of zero-based progression entry indices, kept sorted ascending and deduplicated; empty means unknown.
- [x] On disk, an absent entries list loads as empty, an empty list is omitted when saved, and there is no format version bump.
- [x] Generate pattern stores exactly the entry selected in the Generator form.
- [x] Regenerate preserves the previous pattern's entries in the fresh origin.
- [x] Regenerate same seed preserves the previous pattern's entries in the fresh origin.
- [x] Rebuild accompaniment preserves the previous pattern's entries in the fresh origin.
- [x] Saving and reloading a song round-trips the stored entries.
- [x] The Pattern info popup shows the entry line immediately after the progression line for generated patterns: `entry <n>` for one stored entry, and `entries <n>, <m>` for several (1-based, ascending, comma-and-space separated, with no suffix).
- [x] A generated pattern with an empty entries list (including a legacy pattern from an older file) shows entry unknown.
- [x] A generated pattern whose origin progression cannot be resolved shows entry unknown.
- [x] A generated pattern with any out-of-range stored entry index shows entry unknown.
- [x] A hand-made pattern keeps its existing no-generator-settings line and gets no entry line.
- [x] The existing display-only inference code, its tests, and its documentation wording are removed, and no inference fallback remains anywhere.
- [x] Tests at the existing App-level seam, using its existing helpers, cover form-selected storage, preservation through all three single-pattern actions, save/reload round-trip, the popup singular and plural forms, and the empty, missing-progression, and out-of-range unknown cases; existing generator and model unit tests receive compile-only updates for the new field if needed, with no other new lower-level tests.
- [x] README and in-app help describe stored, never inferred, entries in the Pattern info popup.
