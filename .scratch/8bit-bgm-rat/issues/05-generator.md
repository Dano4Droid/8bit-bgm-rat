# 05: Generator

**What to build:** A faithful Rust port of the source `generator.py` control flow (names and semantics preserved; the Rust `bgm_generator` is never ported or referenced), generalized to 1..256 bars with repeat-span sharing, optional identical-bar sharing, pattern splitting into a pattern pool plus id-reference arrangement, and one-bar regeneration. Patterns store `chord_spans` (first item always at `loc 0`), and mid-bar starting progressions tile correctly. Includes `check_melody` validation per span.

**Blocked by:** 02.

**Status:** ready-for-agent

- [ ] Seed 42, bars 12, a progression with a `repeat` span: arrangement length 12, repeated bars share pattern ids, same seed produces identical output, different seed changes it (seam 10)
- [ ] For every non-final span except `repeat` spans, every pitch class the mask marks `1` appears in melody or sub per the `check_melody` fire-on-change rule; all pitches 0..59
- [ ] Built-in progression 5 at bar 3 yields a pattern with `chord_spans` at `loc 0` and `loc 8`, and one-bar regeneration is deterministic for the same seed
- [ ] Bounded bass search covered by a test case
- [ ] `share_identical=false` yields one definition per non-repeat bar; `true` collapses identical bars (seam 11)
- [ ] Generating with 3/4 and 1/8 writes `beat = 36` and `tick = 6` (seam 12)
- [ ] Quality gate passes
