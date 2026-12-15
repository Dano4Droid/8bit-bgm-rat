# 01: Lock chord progression edits while patterns exist

**What to build:** While the open song's pattern pool is non-empty, every chord-progression mutation is refused through every route the Library offers, so stored progression-entry provenance can never drift. The Chords sub-tab remains fully viewable and browsable — selection, sub-tab switching, and opening item and editor views all work as today, as do previews on the Bass, Drums and Rhythms sub-tabs and every other Library page. The refused mutations are: adding, copying, deleting and renaming a progression; changing its bar count; reordering the progression list; adding and deleting entries; toggling an entry's kind and changing a repeat target; changing an entry's step; and mask edits, including any resulting base change. Each refusal shows a clear message in the Library inline error field telling the user editing is locked until the pattern pool is cleared, pushes no undo snapshot, and does not mark the song dirty. With an empty pool, all Chords editing works exactly as today, including the existing reference guards that refuse deleting a progression still used by the generator or presets.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] While the pattern pool is non-empty, adding a progression is refused through the list focus, the action bar, and the generic list actions.
- [x] While the pattern pool is non-empty, copying a progression is refused through the list focus, the action bar, and the generic list actions.
- [x] While the pattern pool is non-empty, deleting a progression is refused through the list focus, the action bar, and the generic list actions.
- [x] While the pattern pool is non-empty, renaming a progression is refused through the list focus, the action bar, the shared name editor, and the generic list actions.
- [x] While the pattern pool is non-empty, changing a progression's bar count is refused.
- [x] While the pattern pool is non-empty, reordering the progression list (including the keyboard reorder route) is refused and list order is unchanged.
- [x] While the pattern pool is non-empty, adding an entry is refused.
- [x] While the pattern pool is non-empty, deleting an entry is refused.
- [x] While the pattern pool is non-empty, toggling an entry's kind is refused.
- [x] While the pattern pool is non-empty, changing an entry's repeat target is refused.
- [x] While the pattern pool is non-empty, changing an entry's step is refused.
- [x] While the pattern pool is non-empty, mask edits are refused, including any resulting base change, and at least one mask edit is probed through a mouse click.
- [x] Every refusal above leaves progression content and list order unchanged, shows a clear clear-the-pool message in the Library inline error field, pushes no undo snapshot, and does not mark the song dirty.
- [x] While the pattern pool is non-empty, browsing still works: progression selection, sub-tab switching, and opening item and editor views on the Chords sub-tab.
- [x] Previews on the Bass, Drums and Rhythms sub-tabs and every other Library page are unaffected by the lock.
- [x] With an empty pattern pool, all Chords editing works exactly as today, including reorder, and deleting a progression still respects the existing reference guards for the generator and presets.
- [x] Tests at the existing App-level seam, using its existing helpers, cover each mutation family and route above, browsing still working, no dirty flag and no undo step on refusal, and empty-pool behaviour preserved.
- [x] README and in-app help describe the chord-editing lock while patterns exist and clearing the pattern pool as the unlock.
