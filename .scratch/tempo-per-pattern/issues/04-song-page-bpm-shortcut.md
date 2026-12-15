# 04: Song-page BPM shortcut

**What to build:** A Song-page keyboard shortcut changes the song-default BPM without regenerating. `t` moves to the next higher allowed tempo and `Shift+T` to the previous lower one, from either pane, with persistent header feedback, undo/dirty safety, playback stopping, and explicit pattern overrides left untouched.

**Blocked by:** 01 (Per-pattern timing reset)

**Status:** ready-for-agent

- [ ] On the Song page, `t` moves the song-default BPM to the next higher value in 80, 92, 104, 120, 133, 150, 171, 184 BPM and wraps from 184 to 80; `Shift+T` moves to the next lower value and wraps from 80 to 184.
- [ ] The shortcut works from either the pattern pool or arrangement pane focus and is swallowed by dialogs, Pattern info, help, tracker, and generator overlays under existing precedence.
- [ ] `Shift+T` accepts the same terminal event forms as `Shift+G` (uppercase `T` with or without reported SHIFT, or lowercase `t` with SHIFT) and rejects Ctrl/Alt; plain `t` without Shift cycles forward.
- [ ] A current speed not in the allowed list follows the Generator tempo row's index-0 fallback: forward reaches raw 312 / 92 BPM, backward reaches raw 156 / 184 BPM.
- [ ] Each press changes only the song generator speed: no pattern steps, origins, layouts, step overrides, arrangement slots, or play range are rewritten and nothing regenerates.
- [ ] Inherited patterns follow the changed song-default BPM while patterns with explicit speed overrides keep their own tempo.
- [ ] Each press pushes one undo snapshot, restores/applies through undo/redo, marks the song dirty, clears the song's stored generator preset to manual (`None`), and shows transient status `BPM <bpm>`.
- [ ] If song playback is active when BPM changes, playback stops and stays stopped at the new tempo.
- [ ] The Song page's first header line displays the song-default BPM as `BPM <bpm>`, visible regardless of per-slot effective BPM overrides.
