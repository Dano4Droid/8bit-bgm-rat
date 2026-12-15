# 03: Step-0 timing override clearing

**What to build:** A step-0 speed, meter, or step-note override can be cleared back to inheriting the song default from both the Params popup and control-block grid Backspace, without changing existing per-surface clearing behavior elsewhere.

**Blocked by:** 01 (Per-pattern timing reset)

**Status:** ready-for-agent

- [ ] In the Params popup on the control block, Backspace at step 0 clears the focused timing row (speed, meter, or step note) just as it does at steps 1–15.
- [ ] Params step-0 clearing preserves existing session semantics: the first clear in a popup session takes the session undo snapshot and marks the song edited even when the focused field was already inherited, and later clears coalesce into that session snapshot.
- [ ] Control-block grid Backspace at step 0 no longer returns early.
- [ ] Grid clearing at step 0 preserves all-or-nothing semantics: when speed, meter, and step are all already inherited it is a no-op with no snapshot, no dirty mark, and no cursor move; otherwise it clears all three timing fields, pushes one undo snapshot, marks edited, and advances up — wrapping from step 0 to the pad row.
- [ ] Clearing a timing override is undoable and restored by undo/redo like other tracker edits.
- [ ] Layout clearing and lane-field clearing keep their existing behavior.
- [ ] Anchored range-block deletion keeps preserving step-0 timing as before.
