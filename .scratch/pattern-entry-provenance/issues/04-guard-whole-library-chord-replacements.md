# 04: Guard whole-library chord replacements while patterns exist

**What to build:** With a non-empty pattern pool, Apply to song on the Configs tab and Reset in the Library — the two whole-library actions that can replace chord progressions behind the editor's back — may proceed only when the resulting chord progressions are identical to the current ones: the same progression ids, each with equal name, bars, and entries, with progression-list order ignored. A pure ordering difference counts as identical, while a name-only change counts as an edit, including a Reset that would merely restore a built-in progression's name. If any progression would be added, removed, or edited, the action is refused with a message telling the user to clear the pattern pool first — on the app status line for Apply to song, and in the Library inline error field for Reset — with no undo snapshot pushed and no dirty flag set. When the progressions are identical, non-chord library changes in the same action still apply. With an empty pool, both actions work exactly as today, and the existing reference guards for deleting a progression remain unchanged.

**Blocked by:** 01 (Lock chord progression edits while patterns exist).

**Status:** done

- [x] With a non-empty pattern pool, Apply to song is refused when the resulting progressions would add, remove, or edit any progression, with a clear-the-pool-first message on the app status line, no undo snapshot pushed, and no dirty flag set.
- [x] With a non-empty pattern pool, Reset is refused under the same differing-progressions conditions, with the clear-the-pool-first message in the Library inline error field, no undo snapshot pushed, and no dirty flag set.
- [x] A name-only progression change counts as an edit and is refused for both actions, including a Reset that would merely restore a built-in progression's name.
- [x] When the resulting progressions are identical (same progression ids, each with equal name, bars, and entries), Apply to song and Reset both proceed, and non-chord library changes in the same action still apply.
- [x] A pure progression-list ordering difference with no content change counts as identical and does not block either action, even though reordering the list in the Chords editor is itself refused while patterns exist.
- [x] With an empty pattern pool, Apply to song and Reset work exactly as today, including when the progressions would change.
- [x] The existing reference guards for deleting a progression remain unchanged.
- [x] Tests at the existing App-level seam, using its existing helpers, cover differing chords refused for both actions, identical chords allowed with non-chord changes applying, ordering-only counts as identical, name-only refused, empty-pool behaviour unchanged, and the refusal surfaces with no undo and no dirty flag.
- [x] README and in-app help describe the Apply to song and Reset behaviour while patterns exist.
