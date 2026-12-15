# 02: Effective tempo displays

**What to build:** Every tempo display tells the truth under per-pattern timing. The status line resolves effective BPM for the active playback context, the tracker header shows cursor-effective timing with the song default only when different, and Pattern info always shows effective step-0 timing while retaining origin provenance.

**Blocked by:** 01 (Per-pattern timing reset)

**Status:** ready-for-agent

- [ ] Status-line BPM resolves by playback context: Song playback uses the arrangement pattern at the playhead slot resolved from song defaults through the playhead step; Tracker playback uses the open tracker pattern resolved from song defaults to the playhead step; Preview playback uses the stored preview pattern resolved from song defaults to the playhead step; stopped state uses arrangement slot 0 step 0 when slots exist, otherwise the song default; no open song shows `-`.
- [ ] An out-of-range or missing-pattern Song playhead slot falls back to the song-default BPM, and Preview/Tracker contexts resolve their own pattern regardless of arrangement contents or emptiness.
- [ ] Status-line slot and step fields keep their existing behavior.
- [ ] Tracker header shows cursor-effective timing as `tempo <bpm> bpm <meter.num>/<meter.den> 1/<step>` and appends `(song <song-default bpm>)` only when the cursor-effective raw speed differs from the song generator speed.
- [ ] On the tracker pad row, the header uses the existing clamped step-15 effective resolution.
- [ ] Tracker grid rows, Params popup, and header agree on effective timing at every step; pool-opened and arrangement-anchored tracker views agree after per-pattern reset.
- [ ] Pattern info always shows an effective step-0 timing line (`effective tempo <bpm> bpm  <meter.num>/<meter.den> 1/<step>`) for generated and hand-made patterns, using distinct song-default, origin-snapshot, and step-0-override values in tests so the line provably resolves effective timing.
- [ ] Existing Pattern info origin lines remain present and unchanged as generation provenance.
- [ ] The test-support recording audio backend exposes a test-settable playhead position so playing-status tests can cover non-zero slot/step and Preview contexts without adding a production seam.
