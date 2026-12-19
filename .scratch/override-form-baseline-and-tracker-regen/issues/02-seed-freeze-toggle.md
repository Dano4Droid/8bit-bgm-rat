# 02: `Ctrl+S` seed freeze toggle in the overlay

**What to build:** In the Regeneration overlay (`Ctrl+E`), plain `Ctrl+S` toggles freezing the seed at the pattern's existing seed. If the current `seed` row text differs from the existing seed (origin seed when the pattern has an origin, otherwise the song generator seed), the row is filled with that existing seed so regeneration reuses it; if the row already equals that existing seed, pressing `Ctrl+S` again clears the row back to blank (normal next-seed behavior). A manually typed different seed is replaced on first press and cleared on second press. Works from both Song-page and Tracker-origin overlays. Filling the row behaves exactly like a typed explicit seed (`keep seed` row shows `(seed set)`, preview/commit use it verbatim) and clears stale preview/error feedback.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] The "existing seed" used by `Ctrl+S` is the pattern's origin seed when present, otherwise the song generator seed.
- [x] First `Ctrl+S` sets the `seed` row to the existing seed; a second `Ctrl+S` while the row holds the existing seed clears the row to blank.
- [x] If the `seed` row currently holds a different explicit seed (manually typed or otherwise), first `Ctrl+S` replaces it with the existing seed, and the next clears it.
- [x] `Ctrl+S` works in overlays opened from the Song page and from the Tracker, and for both pattern and arrangement-slot targets.
- [x] While the Regeneration overlay is active, plain `Ctrl+S` (Control, lowercase `s` reported, no Shift) is routed to this overlay toggle before the global save action; it does not save, open Save As, dirty the song, or alter persistent state.
- [x] Other save encodings (for example Shift-reported `Ctrl+Shift+S` or uppercase `S` with Control) keep the existing global save/save-as behavior.
- [x] A `Ctrl+S`-filled seed produces the same preview/commit request as the same seed typed digit by digit, and clears stale preview/error feedback like other overlay edits.
- [x] Other overlay keys and behavior are unchanged; `Esc`/`Close` still retain Tracker-origin forms and discard Song-origin forms.
- [x] Automated app-level tests cover: fill from origin seed, fill from song generator seed fallback, second press clears, typed different seed replaced then cleared, Song and Tracker origins, feedback clearing, and that `Ctrl+S` in the overlay does not save/prompt/dirty; tests assert observable frame text and state, not internals.
- [x] README (Regeneration overlay and global Keys/mouse exception) and in-app help (Regeneration topic, global shortcut help entry) document the `Ctrl+S` seed toggle and its overlay precedence; help text tests updated.
- [x] PTY/visual check confirms pressing `Ctrl+S` visibly updates the `seed` row and pressing it again clears it.
- [x] Formatter check and full Rust test suite pass after the last edit; Python CLI suite remains unchanged and passing.
