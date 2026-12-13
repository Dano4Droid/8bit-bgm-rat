# 09: Generator page & pattern wiring

**What to build:** The generator overlay (opened from Song with `G`) with the enumerated overlay keys (`←`/`→` cycling rows and toggling booleans, `Enter` for booleans, typed digits only for `seed`/`bars`, `numstock` accumulate and clamp, `Backspace` zeroes a typed row, the only field-range refusal being a zeroed `bars` on Generate song). Generate song writes the whole form to `generator`; Generate pattern writes only the new pattern and its `origin` and ignores zeroed `bars`. Pattern editing updates every referencing slot (patterns are 16-step definitions; the arrangement stores id references); Regenerate (`Ctrl+R`/`Ctrl+Shift+R`) and Rebuild accompaniment (`Ctrl+B`); pattern-pool deletion with confirmation and play-range clamping.

*(05 provides the generation algorithm this ticket's Generate boxes depend on.)*

**Blocked by:** 05, 08.

**Status:** ready-for-agent

- [ ] Generator overlay keys behave exactly as the closed design item specifies, including the zeroed-`bars` refusal only on Generate song
- [ ] Generate pattern ignoring a zeroed `bars`; a Generate song refuses with the named message
- [ ] Editing a pattern updates every referencing arrangement slot (story: press Enter on a shared pattern, edit, confirm all slots update)
- [ ] Pattern-pool deletion: deleting a referenced pattern confirms, removes the definition and every slot that used it, clamps the play range (`0/0` when empty), leaves no dangling id; unreferenced needs no confirmation (seam 19)
- [ ] Generator transpose/keep-notes: a `transpose` row commits on confirm and shifts notes only (in place) in the target — pool pattern or whole arrangement; it refuses, keeping the previous `transpose`, if any pitch would leave `0..59`; it writes `generator.transpose` and each shifted pattern's `origin.params.transpose`; the stored transpose applies once to later Generate/Regenerate
- [ ] Generate song writes a valid default `speed` from the source list; both a new song and Generate song store a valid default speed (seam 18)
- [ ] Quality gate passes
