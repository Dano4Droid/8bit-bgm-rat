# 04: Skill guidance and cross-surface verification

**What to build:** Agent-facing guidance teaches the delivered R9 workflow and the full surface is verified unchanged where required. The `bgmrat-api` skill documents per-occurrence variation through `regenerate_arrangement_slot` (including closing-slot drum fill examples via row/param overrides), freeze lane/timing/channel selectors with source tracker display-lane resolution, tracker edits persisting in concrete steps, shared-source clone naming and pool growth, unique in-place behavior, override baseline semantics, and undo/redo. Operation-reference drift and docs checks pass, existing storage/arrangement/analysis/duration behavior and CLI suites remain unchanged, and the accepted ADR/spec are the only design record.

**Blocked by:** 03 (regenerate_arrangement_slot operation).

**Status:** resolved

- [x] `bgmrat-api` skill arrangement/regeneration guidance teaches `regenerate_arrangement_slot` for per-occurrence variation instead of manual duplication, including a slot-specific fill recipe using row/param overrides.
- [x] Skill documents `freeze` lane/timing strings and integer channel selectors `1`–`4` (source effective-layout display-lane order, channel 1 melody equivalence, invalid/alias-duplicate rejection), tracker edits persist and play for active lanes, clone naming `<source name>*` and pool growth, unique in-place sizing, `overrides` partial baseline and origin persistence, and undo/redo restoring pool plus slot.
- [x] Operation reference inventory/drift checks for extended `regenerate_pattern` and new `regenerate_arrangement_slot` pass; documentation checks confirm the accepted ADR is present and no rejected live-override-map design remains.
- [x] Song format remains version `1` with no new fields; canonical save/load round-trip, arrangement lifecycle ops, provenance-based `analyze_song` drum fill, and duration `has_timing_overrides` behavior are unchanged in existing regression suites.
- [x] CLI shaped views and README are untouched; unchanged Python CLI suites pass with no new CLI goldens.
- [x] Full Rust quality gate passes: `cargo fmt --check` and `cargo test`; final tree/worktree state follows repo ticket workflow.
- [x] No stale design wording remains in tickets/spec/ADR/skill that contradicts channel selectors, freeze, or generation-time materialization.
