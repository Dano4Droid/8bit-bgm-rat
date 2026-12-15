# 05: Help and README documentation

**What to build:** The in-app help and README describe the per-pattern timing reset, effective tempo displays, step-0 override clearing, and Song-page BPM shortcut, plus the compiler/resolver timing divergence, so the documented contract matches the app.

**Blocked by:** 01 (Per-pattern timing reset), 02 (Effective tempo displays), 03 (Step-0 timing override clearing), 04 (Song-page BPM shortcut)

**Status:** ready-for-agent

- [ ] The in-app help overlay documents the Song-page `t`/`Shift+T` BPM shortcut and Song page header BPM.
- [ ] The in-app help overlay documents effective tracker timing, the header's `(song <bpm>)` qualifier, step-0 Params/grid override clearing, and Pattern info's effective timing line in the appropriate topics.
- [ ] Help-row tests assert the new shortcut and effective-timing/step-0-clearing wording renders in the expected topics.
- [ ] README covers the Song page shortcut and header BPM, the status-line BPM paragraph, Tracker effective header and per-pattern reset semantics and step-0 clearing, Pattern info effective timing line, and Generator/compile per-pattern timing with the deliberate divergence note.
- [ ] Tracker resolver and compiler module documentation no longer describe timing as cumulative across arrangement slots, and consistently describe the per-slot reset and preserved musical channel carry.
- [ ] README changes are verified by reading; observable wrapper strings match the implementation (`BPM <bpm>`, `tempo <bpm> bpm <meter> 1/<step>`, `(song <bpm>)`, `effective tempo <bpm> bpm  <meter> 1/<step>`).
