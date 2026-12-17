# 02: Generation warnings on generate/regenerate results

**What to build:** Generating a song (or re-rolling one pattern) that produces a degenerate melody lane says so in the result itself, so an agent learns immediately instead of fetching every pattern to audit grids by hand — and the skill's audit checklist consumes the warnings while keeping the manual audit as backstop.

**Blocked by:** 01 (Duration reads, generator BPM view, and skill duration guidance)

**Status:** ready-for-agent

- [ ] `generate_song` and `regenerate_pattern` results always carry `warnings` (empty array when clean); no existing result fields change
- [ ] At most one melody warning per pattern, in generated order, precedence empty > single-pitch > sparse, with exactly these templates: empty → `pattern <id> (<name>): melody lane empty`; single-pitch → `pattern <id> (<name>): single-pitch melody`; sparse (2–3 onsets, ≥2 pitches) → `pattern <id> (<name>): sparse melody (<n> onsets)`
- [ ] 0 onsets yields only the empty warning; exactly 1 onset yields single-pitch; 2–3 onsets at one pitch yield single-pitch, not sparse
- [ ] Onsets are stored melody-lane pitches over the pattern's steps; holds and rests are not onsets
- [ ] Warnings are computed inside the generator operations from the patterns just generated, before commit — not in the CLI or the result encoder; `regenerate_pattern` warnings scope to that one pattern only
- [ ] Warnings never fail the operation: commit, single snapshot, dirty marking, playback behaviour, and chat summaries are exactly as today
- [ ] No warnings on `generate_pattern` / `rebuild_pattern`; no `analyze_song` op in this ticket
- [ ] Operation reference descriptions/examples for both ops document `warnings` (always present, possibly empty)
- [ ] Skill audit checklist consumes `warnings` (degenerate lanes regenerate before arranging) and keeps the manual per-pattern audit as backstop; sparse threshold wording reconciled with the checklist
- [ ] Tests: empty lane; single-pitch incl. exactly-1 case; sparse at 2 and 3 onsets; clean pattern → `[]`; regenerate scope (clean regen yields `[]` even when other patterns are degenerate); Hold/Rest-only lane counts empty; multi-pattern order; verbatim strings; chat summaries unchanged
- [ ] `cargo test` and `cargo fmt --check` pass
