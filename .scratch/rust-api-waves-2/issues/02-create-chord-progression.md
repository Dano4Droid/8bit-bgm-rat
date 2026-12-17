# 02: `create_chord_progression` bulk atomic create

**What to build:** A new Fresh-mode chord-library operation that creates a whole chord progression in one call and one snapshot. The payload carries `name` (required string), `bars` (required, 1–256) and `entries` (required non-empty array). Each entry has a `loc` plus exactly one of `notes` (12-cell mask string) or `repeat` (an earlier entry index); repeat entries are supported because shipped default progressions use them. The id is auto-allocated by the existing next-id rule, and the name accepts any string with no invented emptiness or uniqueness rule. Malformed masks and both/neither/null entry fields are rejected at parse before the chord lock; otherwise the locked-pattern-pool refusal runs first, then whole-progression validation (`bars` range, non-empty strictly ascending locs in range, mask has a `1` or `3` cell with no root-required rule, repeat target earlier with matching whole-bar spans). Any failure creates nothing. Success pushes one snapshot, marks dirty once, appends the progression, and returns the existing library-item-added result shape with `kind: "chords"` and summary `Added chord progression "<name>"`. Unknown payload fields (including `base`) are ignored. The shipped skill's chord-mask cookbook is updated to make this operation the primary progression recipe.

**Blocked by:** None

**Status:** resolved

- [x] Mask-only and repeat-entry progresses are created atomically with auto-allocated id, appended at the end of the chord library.
- [x] Parse-layer rejections (bad field types, entry not an object, invalid 12-cell mask, both/neither `notes`/`repeat`, null entry field) occur before the chord-lock check; operation-layer rejections run lock first, then `bars` range, empty entries, ordering, loc range, mask required/tone rule, and repeat span rules, naming the 0-based entry index (or `bars`) and reason.
- [x] Failure creates nothing; success returns `{kind: "chords", id, name, index, summary}` and takes exactly one snapshot with one dirty mark.
- [x] Refused while the pattern pool is non-empty with the existing chord lock message.
- [x] Operation-reference entry is present and inventory cross-checks pass; skill cookbook leads with this operation and keeps the per-cell diff as fallback.
- [x] Tests cover the cases above and observe results through the existing operation-execute and API seams.
