# 07: UI shell, piano strip, Songs/Configs/Export

**What to build:** The app becomes drivable: tab bar (`Songs`, `Configs`, `Song`, `Library`, `Export`), status line, hint row, and the shell-owned piano strip above the hints on every screen and overlay (fixed five-octave keyboard 0..59, persisted input octave band, `<<`/`>>` and `Alt`+`Left`/`Right`, click-to-audition through the audio trait, `Alt`+arrow and arrow dimming at the ends). The three adjacent tabs work: Songs (open/rename/delete/reload list without touching state), Configs (template list: New from built-ins, Rename, Delete with confirmation, Refresh; apply/save-from wiring lands in ticket 10), Export (export with named errors, previous `export/music.json` byte-identical on failure). The Song/Library tabs appear but show placeholders. A recording fake audio backend proves audition requests.

**Blocked by:** 03, 06.

**Status:** ready-for-agent

- [ ] Whole-shell render seam: strip rows appear above the hint row on every screen and overlay, iterating the registry; overlay content ends above the strip; exactly one strip on the tracker screen; the 28-row ladder drops drum abbreviations while range bars remain (seam 1)
- [ ] Shell layout seam: the pure `(frame_area) -> rows` function with the exact degradation ladder for heights 30+, 29, 28, 27 and below (seam 2)
- [ ] Shell input seam: octave changed and clamped, arrows dimmed at the ends, audition emitted for the right note and tone with no step written, no dirty flag, cursor unmoved, refused during any playback (seam 3)
- [ ] Strip geometry and hit-testing seam: key rects, input-band span exactly `12*o ..= 12*o + 11`, range bars from `melo_lowest_note`/`BASE_HIGHEST_NOTE = 26`, `melody_low` wins over `preset_low`, marker cells (Pitch sets, Hold keeps, Rest clears), `(strip_layout, cell) -> key note | octave-down | octave-up | none` (seam 4)
- [ ] `[`/`]` wraps across all five tabs; a strip click while a dialog is open does nothing (seams 1, 3)
- [ ] Songs: renaming and deleting a song file updates the list without touching state; quitting with a dirty song offers Save / Discard / Cancel and Cancel aborts (seam 17)
- [ ] Save As with `Ctrl+Shift+S`; opening and creating a song with unsaved changes offers the same Save / Discard / Cancel prompts as quitting (stories 2, 8)
- [ ] `src/ui/widgets/` is created here (first consumer) with the shared table, text field and confirm dialog; later tickets consume these widgets
- [ ] Shell-level mouse-target registry convention: every targetable element records its rect+action per render pass, topmost-rect resolution, wheel scrolling (story 51)
- [ ] Status-line transient messages: `Copied`, `Pasted`, `Undone`, `Cannot undo`, `Redone`, `Cannot redo`, `No copied data`, `Cannot paste`, `Pasted past the bar`, `Saved`, `Loaded`, `Exported`; cleared on next edit or after two seconds
- [ ] Export with no slots or no patterns shows the named error and leaves any previous `export/music.json` byte-identical
- [ ] `?` toggles a content-area help overlay listing the keymap; the screen registry includes Help; the piano strip stays visible while it is open; covered by the whole-shell render seam (seam 1)
- [ ] Quality gate passes
