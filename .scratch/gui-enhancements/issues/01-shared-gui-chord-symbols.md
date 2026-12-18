**Status:** done
- [x] Library Chords editor mask header and entry rows render shared sharp-spelled `<Note><quality>` symbols for non-C roots and major/minor/dim/aug/sus/seventh/mixed qualities; the Roman-numeral prefix is gone.
- [x] Library repeat entries, missing entries, and invalid/empty entries keep their existing display and behavior.
- [x] Tracker header span label and span-editor span/entry labels render the shared symbol; extra-span loc suffix and base display remain intact.
- [x] Pattern-info popup span lines render the shared symbol with existing base display intact.
- [x] No GUI path uses the legacy unsorted chord decoder (review/diff evidence); tests cover rendered labels for representative non-C, seventh, and mixed qualities and assert behavior through the existing GUI render/interaction seam.
- [x] Existing Tracker/Library/pattern-info behavior tests outside chord text remain green; Help and README chord-label notes are updated where they describe GUI labels.
- [x] Formatter check, full Rust test suite, and unchanged Python CLI test suite pass after the last edit.