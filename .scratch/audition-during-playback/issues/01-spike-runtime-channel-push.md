# 01: Spike — prove the runtime channel push

**What to build:** Empirical proof that the feature's chosen mechanism works on the real audio backend: push a fifth pyxel channel onto the global channel pool at runtime, run a four-channel transport loop, play a note on the fifth channel, and confirm both run concurrently with independent `play_position` values. This ticket lands no feature code — its deliverable is the verdict.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A script or throwaway program (removed after the run) pushes one additional channel onto the global pool via the mutable channels guard, before or during a transport play
- [x] The transport loop plays with its four channels while the fifth plays an audition note simultaneously
- [x] Both report independent, advancing `play_position` values during the overlap
- [x] The run happens on a machine with a working audio output device (SDL audio init succeeds; without it the mixer callback never runs and `play_position` never advances)
- [x] The verdict — pass or fail, with the observed positions — is recorded as this ticket's Answer
- [x] On failure: stop and report; do NOT proceed to implementation and do NOT silently switch to the fork fallback (raising pyxel's compile-time channel count with a vendored dependency is a new decision requiring user approval) — not triggered; the spike passed
- [x] No feature code, no trait changes, no test changes are committed by this ticket

## Answer

**Verdict: PASS** (2026-12-13, this machine). The runtime channel push works: a fifth
channel pushed onto pyxel's global pool during a running four-channel transport mixes
concurrently with independent, advancing `play_position` values. Implementation may
proceed on this mechanism; the fork fallback is not needed.

Method (throwaway harness, deleted after the run): the real app seam for the transport
— `audio::init()` then `Audio::play` looped over the compiled
`tests/fixtures/compile_song.json` song (2 slots, 444 ticks) through the production
`PyxelSink`. After 400 ms of playback, `pyxel::Channel::new()` was pushed onto the
mutable `pyxel::channels()` guard (pool length 4 → 5) **during** the transport play —
stricter than the feature's push-at-init. A looped `RcSound` set with the same
`Sound::set` call and compiled data the sink uses was played on the fifth channel.
Both channel 0 and channel 4 `play_position()` were sampled every 50 ms for 3 s.

Observed evidence (two consecutive runs, identical results):

- `audio::init()` reported `Ready` (SDL audio init succeeded; stderr empty — no
  audio-device failure), so the mixer callback was running.
- Before the push, transport ch0 already read `Some(0.395)`; after the push the pool
  read length 5, and the fifth channel's `set`/`play` both returned `Ok`.
- 60/60 samples had both channels playing; transport ch0 advanced 0.395 s → 3.367 s
  while the fifth advanced 0.0 s → 2.972 s — 59/59 consecutive increases for each.
- The two positions differed by ≈0.395 s (the start offset) in all 60 samples: they
  advance independently, neither is a copy of the other, and neither stalls or stops
  the other.

Caveat: the audition-side sound reused compiled channel data looped, rather than a
one-note `preview_channel` build; the mixing/`play_position` path exercised is the
same one a preview sound takes. Audible output was not metered (no microphone) — the
ticket's criterion was concurrent mixing with independent advancing positions, which
is what `play_position` advancement in the render callback measures.

## Comments
