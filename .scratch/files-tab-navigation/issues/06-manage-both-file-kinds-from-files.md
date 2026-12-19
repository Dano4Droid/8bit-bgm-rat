# 06: Manage both file kinds from Files: rename, delete, refresh, selection

**What to build:** F2/Rename and Del/Delete act on the selected row of either kind using the explicit file name from the row instead of picker state. SFX rename and delete work in music mode through a stateless SFX path over the workspace SFX folder (without an active SFX document), using the existing per-kind confirmation, validation, and overwrite rules. Active-file binding rules stay: renaming the open file rebinds it; deleting the open song clears its binding and leaves an untitled dirty song; deleting the open SFX clears its filename/saved binding while the SFX editor stays open and dirty in SFX mode; deleting an inactive row changes only the list. F5 and the Refresh button reload both groups (songs + stateless SFX listing). Selection follows the same file (kind + name) across refreshes when it still exists, otherwise clamps the previous index to the new length, and scroll keeps the selection visible. Rename/Delete/Refresh with no selection (or an empty table) are no-ops. The list refreshes after rename/delete mutations; a failing source empties only its group with an error status.

**Blocked by:** 04: Files table lists songs and SFX in one combined table

**Status:** ready-for-agent

- [ ] F2/Rename on a selected song row or SFX row prompts and renames that file with existing validation/confirmation rules; renaming the open song or open SFX rebinds the active document; after success the list refreshes and selection follows the renamed file.
- [ ] SFX rename works in music mode with no active SFX document via the stateless SFX path.
- [ ] Del/Delete on a selected song row or SFX row confirms and deletes that file; deleting the open song leaves an untitled dirty song; deleting the open SFX clears its binding while the SFX editor stays open and dirty in SFX mode; deleting an inactive row only updates the list; the list refreshes and selection follows the same file or clamps.
- [ ] SFX delete works in music mode with no active SFX document via the stateless SFX path.
- [ ] F5 and Refresh reload both groups, including SFX rows with no active SFX document; selection follows the same file (kind + name) when present else clamps the old index to the new length, and scroll keeps the selection visible.
- [ ] Rename, Delete, and Refresh with no selection or an empty table are no-ops (no dialog, no status change).
- [ ] A failing list source empties only its group and shows an error status while the other group still renders.
- [ ] App-seam tests cover rename/delete for both kinds (including active-file binding cases and music-mode stateless SFX operations), Refresh both groups, selection follow/clamp, and no-op selection cases; relevant help/hint text updated; formatter clean and affected tests green.
