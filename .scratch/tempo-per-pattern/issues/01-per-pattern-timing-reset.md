# 01: Per-pattern timing reset

**What to build:** Timing overrides stop leaking across arrangement slots. Every slot starts from the song's default speed, meter, step note, compiler fractional carry, and channel tick phase, while overrides persist forward within their own pattern and existing musical channel inheritance keeps working. Tracker views, tracker audition, song playback, and export all agree on effective timing, and existing song files load unchanged.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A speed, meter, or step override in an earlier arrangement slot does not change the effective timing of a later slot whose steps inherit.
- [ ] A later slot starts its timing from the song generator defaults, and its own step overrides still persist forward through its later steps until changed.
- [ ] At each slot boundary, compiler fractional carry and every channel's tick phase reset together, so every channel's emitted token count equals the compiled tick total and slot slices stay aligned.
- [ ] Musical channel/lane state (tone, volume, gate/quantize, note/pattern state) still carries across slots as before, and the existing layout-change channel reset still behaves as before.
- [ ] Tracker timing resolution in anchored mode replays earlier slots only for lane state; timing resolves from song defaults through the target pattern's own steps up to the cursor. Pool mode resolves the same way.
- [ ] Pool-opened tracker timing, arrangement-anchored tracker timing, tracker one-bar audition, song playback, and export agree after a pattern timing override.
- [ ] Existing compile fixture expectations and affected timing/layout tests are updated to the new per-slot timing contract without pinning the old cross-slot leak.
- [ ] No schema, serialization, or format-version change; existing files load byte-for-byte unchanged with no migration or load-time rewrite.
