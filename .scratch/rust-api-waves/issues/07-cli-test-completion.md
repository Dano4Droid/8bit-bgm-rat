# 07: Python CLI test completion for shipped library reads

**What to build:** Five already-shipped `library` CLI behaviours that a review found correct but unpinned get tests, so future CLI changes cannot silently regress them.

**Blocked by:** None (can start immediately — disjoint from the Rust waves)

**Status:** resolved

- [x] Multi-root mask pins the last-`2`-cell root rule (a mask with two `2` cells renders the later root)
- [x] Repeat-parenthetical omission pinned: repeat-of-repeat and out-of-range repeat targets render without the parenthetical root
- [x] Mask with no `2` cell and no `base` falls back to root `C`
- [x] Chord detail with an empty progression name renders sanely (no crash, pinned exact output)
- [x] `--json` success through `library <family> <id>` filters prints envelope with exit 0 (only the unknown-id `--json` refusal is pinned today)
- [x] Tests-only unless a case exposes a bug — any bug found is fixed in this ticket with its test; full Python suite green
