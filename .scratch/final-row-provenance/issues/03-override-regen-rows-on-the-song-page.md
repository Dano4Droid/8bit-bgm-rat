# 03: Override regen rows on the Song page

**What to build:** With a generated pool pattern selected on the Song page, `b`/`B` toggles the bass regen row and `d`/`D` toggles the drums regen row. Toggling only stores the choice — it leaves the pattern's steps untouched — and the next regeneration or rebuild applies it. Toggles are undoable, mark the song dirty, and show a status message. The pattern-info popup reports both stored choices as regen rows while retaining the existing bass quantize field. Hand-made patterns are unaffected; a shared pattern id changes all of its arrangement slots, and copies inherit choices but toggle independently.

**Blocked by:** 02 (Preserve regen rows through single-pattern actions).

**Status:** done

- [x] With pool focus and a generated pattern selected, `b`/`B` toggles bass and `d`/`D` toggles drums. Shift is accepted; Control and Alt do not reach the page. `d` still duplicates only when the arrangement pane has focus.
- [x] Toggling stores only the chosen lane's row. The pattern's steps remain byte-identical before and after, and the other lane's stored choice is unchanged.
- [x] Each toggle pushes one undo snapshot, marks the song dirty, and then shows a status message naming the lane, the new row and the need to regenerate. One undo restores the previous choice.
- [x] Hand-made patterns ignore both keys, change no choice, mark nothing dirty, and push no undo snapshot.
- [x] The pattern-info popup shows `bass <id>  <name>  quantize <q> · regen row <basic|final>` and `drums <id>  <name> · regen row <basic|final>`, preserving all existing fields; hand-made patterns keep their no-origin message with no row marker.
- [x] A pattern id shared by multiple arrangement slots observes the same regenerated steps, and a copied pattern inherits both choices and can then be toggled independently.
- [x] Whole-shell key and render tests cover both keys and cases, status, dirty and undo, unchanged steps, lane independence, hand-made no-ops, exact popup text, shared slots and copy inheritance.
- [x] Help and README document the Song-page `b`/`d` toggles and the `regen row` wording.
- [x] Quality gate passes from the project's configured shell.
