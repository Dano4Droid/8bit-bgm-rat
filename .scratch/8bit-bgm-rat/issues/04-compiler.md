# 04: Compiler

**What to build:** A faithful Rust port of the source `sounds.py` `compile`/`putNotes` contract producing the `music.json` 4×5 channel format, plus range slicing. Compiled speed is 1 (120 ticks/second); the `notes` string is sliced and indexed by tokens, tone/volume/effect one char per tick. An all-rest lane stays a per-tick `r` run, never a shortened one. If invoked on a library with no tones (bypassing the UI guard), returns a typed `CompileError::NoTone`.

**Blocked by:** 02.

**Status:** ready-for-agent

- [ ] Fixture parity: a committed input fixture and `tests/fixtures/compile_expected.json`, generated once from the Python source; the Rust test compares the compiler's output against that file and never invokes Python (seam 7)
- [ ] The fixture covers two arrangement slots with cumulative lane and timing state across the slot boundary, step-0 lane controls in slot 0, a step `speed` override, and slot 1 omitting its step-0 controls
- [ ] An all-rest lane compiles as a per-tick `r` run
- [ ] A zero-tone library yields typed `CompileError::NoTone`
- [ ] Range slicing matches the source `range_sound` for a shortened tone string (part of seam 13)
- [ ] Quality gate passes
