# 04: SFX file lifecycle and unified undo/redo

**What to build:** Complete SFX file management in the Open picker and the SFX document's unified snapshot undo/redo history, including saved-marker/dirty safety when the active file is deleted.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Open picker supports arrows/PageUp/PageDown/Enter/Esc, `F2` Rename, `Delete` with confirmation, `R` Refresh; rename/delete refresh the list and selection; load errors are surfaced.
- [ ] Saved Rename moves the file and rebinds the active SFX name when renaming the active file; Rename on an untitled SFX is disabled with a `save first` status.
- [ ] Save As validates and writes to a new name, rebinds the active name, preserves undo history while recording the saved snapshot at the new name, and clears dirty; cancel/failure leaves binding/dirty/history unchanged.
- [ ] Deleting the active saved file removes the file, clears the name binding and saved-snapshot marker, keeps the editor open as an untitled dirty SFX, and refreshes the picker; the editor does not close and SFX mode remains active.
- [ ] Open picker browsing/renaming/deleting does not guard the current dirty SFX; choosing a file to load runs Save/Discard/Cancel, with Cancel staying in the picker/editor.
- [ ] Unified SFX snapshot history powers `Ctrl+Z`/`Ctrl+Y` regardless of focus: text edits and voice add/remove are undoable; consecutive plain typing/deletion runs coalesce while paste, newline, structural edits, focus changes, and voice mutations close a typing group.
- [ ] New/Open reset history; Save keeps history and updates saved marker; Save As records saved marker at new name; redo clears after any new edit.
- [ ] Undo/redo clear dirty only when a filename is bound and restored content matches the saved marker; untitled documents (including after deleting the active saved file) remain dirty after edits until Save/Save As, and edit→undo stays dirty.
- [ ] Status messages cover rename/delete/save-as successes and errors; picker errors/refusals are user-visible.
- [ ] Tests cover service/storage and App shell seams with temporary directories and recording audio.
