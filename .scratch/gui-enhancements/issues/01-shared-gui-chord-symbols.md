# 01: Shared GUI chord symbols everywhere

**What to build:** Every visible GUI chord label uses the shared sorted chord-symbol decoder and renders `<Note><quality>` symbols. The Library Chords editor header and entry rows show the shared symbol without the Roman-numeral prefix; repeat, missing, and invalid entry handling stays unchanged. Tracker header and span-editor labels show shared symbols with the existing extra-span loc suffix preserved. Pattern-info popup span lines show shared symbols with existing base information preserved. The legacy unsorted GUI chord decoder is deleted. No API/format/CLI change.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Library Chords editor mask header and entry rows render shared sharp-spelled `<Note><quality>` symbols for non-C roots and major/minor/dim/aug/sus/seventh/mixed qualities; the Roman-numeral prefix is gone.
- [x] Library repeat entries, missing entries, and invalid/empty entries keep their existing display and behavior.
- [x] Tracker header span label and span-editor span/entry labels render the shared symbol; extra-span loc suffix and base display remain intact.
- [x] Pattern-info popup span lines render the shared symbol with existing base display intact.
- [x] No GUI path uses the legacy unsorted chord decoder (review/diff evidence); tests cover rendered labels for representative non-C, seventh, and mixed qualities and assert behavior through the existing GUI render/interaction seam.
- [x] Existing Tracker/Library/pattern-info behavior tests outside chord text remain green; Help and README chord-label notes are updated where they describe GUI labels.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.
