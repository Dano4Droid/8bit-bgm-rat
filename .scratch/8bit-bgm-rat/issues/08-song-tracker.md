# 08: Song page & tracker

**What to build:** The Song page (arrangement table, transport, play range, pattern list) and the tracker: cursor grid editing for melody/bass/sub/reverb lanes with note entry via the one-octave keyboard palette, tone/volume/gate/note controls (per-lane `Tone / Volume / Gate / Note`; `effect` is a compiled output only), step `speed` override, range operations (select, copy, transpose, paste with full-width handling, delete), tracker transport slot anchor and `slice_start_tick`/`seek_tick` seek, params popup, tone editor, dialog keys, labelled undo (song-snapshot based, stops at 100, copy/transpose add nothing), dirty flag and save. Pattern list and arrangement slot operations: pool `Copy to new pattern` / `Copy independent`; arrangement `Ins` insert reference, `D` duplicate, `Del` remove, `Ctrl+↑/↓` move (stories 21-22, with referenced-deletion confirmation); tracker-side `Ctrl+B` (Rebuild), `Ctrl+R`/`Ctrl+Shift+R` (Regenerate new/same seed — operations owned by 09), and `Ctrl+Up`/`Ctrl+Down` bar-start navigation. The drums grid: hex key entry `1`–`9`/`A`–`F`, hold/rest/null semantics, click cycling, drum auditions (refused during playback).

**Blocked by:** 07.

**Status:** ready-for-agent

- [ ] Song transport and defaults seam: new song yields preset-0 generator block and `playback 0/0`; Generate song sets `play_start = 0`, `play_end = arrangement.len() - 1`; `Ctrl+Shift+Backspace` resets the whole range; slot removal/movement clamps handles with `start <= end`; empty arrangement stores `0/0` (seam 18)
- [ ] Drums grid reducer seam: hex key with matching instrument overwrites and advances, key with no match returns `None` and moves nothing, `0`/`Space`/`Backspace` write `null`, `Ctrl+C` replaces final with basic as one mutation, arrow wrap across steps and rows (seam 20)
- [ ] Drum entry writes while playback runs but does not audition; audition fires when stopped
- [ ] A click cycle walks hold → existing keys ascending → hold; a 16-cell row of `null` cells round-trips through save/load
- [ ] Range operations match the source tracker: range slicing (`slice_start_tick`/`seek_tick` seek), range-mode `Backspace`, wave `Backspace`, inherited-field edit baselines
- [ ] Quality gate passes
