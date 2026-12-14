# 01: Replace a slot's pattern reference with `p`, insert with `Shift+P`

**What to build:** On the Song page, plain `p` re-points the arrangement slot at the cursor to the selected pool pattern, and `Shift+P` (or `Insert`, unchanged) inserts a new slot there. Replace changes one reference: the slot count, play range, cursor, pane focus, pattern definitions, other slots and a running transport are all untouched, and replacing a slot with the pattern it already holds is a true no-op. A replace is one undo step and marks the song dirty; neither key shows a status message. The arrangement action bar gains a `Replace` button, and the help overlay, README and main spec state both bindings.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] `p` on the Song page replaces the reference in the slot at the arrangement cursor with the selected pool pattern, whichever Song pane has focus
- [x] `Shift+P` and `Insert` insert a new reference at the cursor, keeping today's range-growth rule
- [x] Replace leaves the slot count, play range, arrangement cursor, pane focus and every pattern definition unchanged; slots that shared the old pattern still compile it
- [x] Replacing a slot that already holds the selected pattern pushes no snapshot, sets no dirty flag and changes nothing
- [x] A real replace is exactly one undo step (`Ctrl+Z` restores the previous reference) and marks the song dirty; neither key sets a status message
- [x] Replace on an empty arrangement inserts the reference at slot 0 with range `0/0`; a cursor past the end clamps to the last slot
- [x] A running song transport keeps playing across `p` and `Shift+P` with no stop recorded
- [x] The arrangement action bar offers `Replace` beside `Insert ref`, and clicking it repeats the keyboard's replace through the mouse registry
- [x] The `?` help overlay lists both bindings, and the README Song bullets, the main spec's Song `Arrangement editing` sentence and keymap summary are updated
- [x] Shell-seam tests cover replace, the no-op, empty fallback, insert growth, playback continuity, the mouse button and the help text
- [x] Quality gate passes
