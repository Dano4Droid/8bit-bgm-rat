# 02: Rename a pool pattern from the Song page

**What to build:** On the Song page, `F2` opens a bordered "Rename pattern" prompt for the selected pool pattern, whichever pane has focus, prefilled with the current name and the caret at the end. `Enter` applies the trimmed name, `Esc` cancels; an empty or whitespace-only name is refused inline and the dialog stays open. A successful rename is one undo step that marks the song dirty and shows a transient `Renamed` on the status line; the pool row and every arrangement slot referencing the pattern show the new name, while ids, slot order, play range and playback state are untouched. Playback continues across the dialog and the rename. `F2` with an empty pool opens nothing, and `F2` keeps its existing meanings on the Songs, Configs and Library lists. The help overlay lists the binding, and the README and main spec document it.

**Blocked by:** 01 (pattern-name charset and shared dialog error clearing).

**Status:** done

- [x] `F2` on the Song page opens the prompt for the selected pool pattern whichever Song pane is focused, prefilled with the current name and the caret at the end
- [x] The field edits like the other text prompts, accepts printable ASCII including `*`, and caps typing at 64 characters; `Enter` commits the trimmed value and `Esc` cancels with name, dirty flag and undo stack unchanged
- [x] An empty or whitespace-only commit keeps the dialog open showing `enter a name` with the name unchanged; typing a valid name clears that inline error
- [x] Confirming the unchanged name closes the dialog with no undo snapshot and no dirty flag
- [x] A real rename is exactly one undo step (`Ctrl+Z` restores it, `Ctrl+Y` reapplies it while not playing), sets the dirty flag, and shows `Renamed`
- [x] After a rename the pool row and arrangement rows show the new name, and pattern ids, slot order, play range and playback state are unchanged
- [x] Opening the dialog and renaming while the song plays keeps the transport running and records no stop
- [x] `F2` with an empty pool opens no dialog, and `F2` on the Songs, Configs and Library lists is unchanged
- [x] The `?` help overlay's Song-page group lists `F2 rename the selected pool pattern`, and the Lists group's `F2 rename` line stays
- [x] The README Song bullets and Dialogs text-prompt list, the main spec's Song `Pattern creation` sentence and keymap summary, the shared text-field paragraph, and the tracker `Pattern actions` sentence (dropping the stale `rename`) are updated
- [x] The shell-seam tests listed in the spec's Testing Decisions pass, including the no-op, redo, empty-pool and playback cases
- [x] Quality gate passes
