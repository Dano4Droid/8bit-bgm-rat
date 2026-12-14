# 03: Chord-span preservation, regressions and docs

**What to build:** The editor and visibility surfaces hold together across the rest of the app: authored spans survive regeneration, rebuilding, save/reload and pattern copying, the empty-span fallback behaves as the app design says, and no existing tracker or non-tracker binding regresses. The user-facing README tracker section and the authoritative app design spec are updated to match the shipped behavior. A full-shell pass exercises the remaining scenarios on top of the editor and visibility tickets.

**Blocked by:** 01, 02.

**Status:** ready-for-agent

- [ ] A span authored at step 8 survives `Ctrl+R` and `Ctrl+B`: the non-empty span list is unchanged and regeneration does not fall back to a single library entry.
- [ ] Deleting the sole span then running `Ctrl+R` stores exactly one span at step 0 whose mask and base are the resolved first entry of the song generator's progression; deleting the sole span then running `Ctrl+B` on a pattern with a melody leaves the spans empty.
- [ ] Authored spans survive save, reload and copying the pattern.
- [ ] `Ctrl+K` opens no popup and changes nothing on Songs, Configs, Song, Library, Export, or with the Generator overlay open.
- [ ] Trackers on patterns without spans and every existing tracker popup keep their bindings and behavior; the transport, compiler and export outputs are unchanged.
- [ ] After editor writes (bootstrap, replace, delete-to-empty) the song still passes the existing validation.
- [ ] The README tracker section documents the `Ctrl+K` popup, its key map, the non-destructive semantics and the visibility surfaces.
- [ ] The authoritative app design spec's Song pool-columns, tracker-header and Tracker-keymap sentences are updated to match the shipped behavior (the in-app help overlay stays unchanged).
- [ ] The preservation and regression branches are covered in their own new test module, separate from the editor tests and within the test-file ceilings; the quality gate passes.
