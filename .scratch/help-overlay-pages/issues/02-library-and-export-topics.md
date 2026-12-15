# 02: Library and Export help topics

**What to build:** The multi-page help keymap gains a full Library topic and an Export topic, using the pager from ticket 01. Library is organized by Focus, Sub-tabs, Lists, Editor, Actions and all seven sub-editors (Presets, Chords, Bass, Drums, Rhythms, Tones, Instruments), including shared name-editor keys, preview, action-bar keys and buttons. Export covers writing `music.json` and its refusal rules. Content comes from the documented README contract and current handlers; no new bindings are added. Coverage tests guard every required subheading and representative bindings across rendered pages.

**Blocked by:** 01 (Multi-page help pager and current topics).

**Status:** done

- [x] The Library topic appears in the fixed topic order between Song and Export, with subheadings for Focus, Sub-tabs, Lists, Editor, Actions, Presets, Chords, Bass, Drums, Rhythms, Tones and Instruments.
- [x] Library entries fully cover focus cycling (`Tab`/`Shift+Tab`), sub-tab movement/click, list selection/add/rename/delete/reorder, the shared name editor and editor navigation, preview toggling, action-bar movement/run/buttons, and the per-sub-editor rules for all seven library surfaces.
- [x] The Export topic covers `Enter` and the Export button, the output path, and every refusal condition (no open song, empty arrangement/pool, compile failure).
- [x] Entries match the documented README contract and current handlers; no key behavior changes.
- [x] The pager handles the larger body: Library subheadings stay with an entry, continuation pages repeat the Library title and active subheading, and narrow widths wrap/stack without clipping.
- [x] Content coverage tests concatenate all rendered pages at a size that forces multiple pages and assert every required Library subheading, Export's heading, and representative bindings (Library focus, chord entry, drum edit, preview, action run, and Export run).
- [x] No existing pager, input or overlay contract regresses; the quality gate passes from the project's configured shell.
