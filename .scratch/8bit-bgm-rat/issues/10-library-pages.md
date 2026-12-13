# 10: Library pages

**What to build:** The Library tab: all seven sub-pages (Presets, Chords, Bass, Drums, Rhythms, Tones, Instruments editors) with the shared Library form-row rule (click focuses a row; name rows use the one shared append/`Backspace`/`Enter`/`Esc` name editor; numeric rows keyboard-edited, no caret), all field schemes, creation defaults, `P` previews for Drum/Bass/Rhythm rows, `Space` audition with the tone/instrument preview-tone rules and the single audition-note rule (last strip-clicked note on screen, else `melo_lowest_note`), hex instrument keys `1..=15`, instrument Reset key-collision reassignment, rhythm start-with-onset save validation, Chords `bars` inline editing (clamp `1..=256`, shrink/growth refusals per the closed design item), tone-edit undo granularity, and reference guards on deletion against the open song only. List actions on each library page: `Add`, `Copy`, reorder (`Ctrl+↑/↓`), rename (`F2`), plus the Presets `Apply` action that fills the generator form without generating (stories 16, 37; meter/step untouched). Template wiring lands here: `Save from song` and `Apply to song` (apply replaces the library, marks dirty, one undo step; missing referenced tone/drum keys are refused with ids named).

**Blocked by:** 08.

**Status:** ready-for-agent

- [ ] Pattern previews (seam 21): previews belong to the Library Drum/Bass/Rhythm editors, not here. Each preview uses a temporary one-slot one-bar pattern with other lanes all `null` holds and drums tone id 15 when present else the first tone; the compiled channel carries exactly the row's hits; the preview replaces a running arrangement, retargets on row change, stops on row/item/sub-tab/tab change and `Esc`, and leaves song state/dirty/undo untouched; with the recording fake it requests the instrument's wave and sweep at the hit; with audio unavailable the step playhead still advances with no request (seam 21).
- [ ] Library reference block seam: deleting a tone used by the open song's patterns is blocked and names them; instrument named by a library drum digit is blocked; tone/chord/bass/drum named by a preset is blocked; unreferenced deletion succeeds (seam 15)
- [ ] Reset library to built-ins restores built-ins at ids `0..n-1`, keeps custom items at `>= n`, never blocks, leaves every reference resolving
- [ ] Save independence seam: editing a library item in an open song then Save writes only the song file; `Save from song` writes the template; `Apply to song` changes only the song's library, marks dirty, one undo step undoes it; a template lacking a used tone id or drum key is refused with ids/keys named (seam 14)
- [ ] Self-contained open seam: a song alone in an empty tempdir opens, compiles, plays and exports with no other file present (seam 16)
- [ ] Chords `bars` editing: clamp `1..=256`; shrink refused when it would cut a mask or repeat/source span or leave an entry at/after `bars * 16`; growth refused when a trailing repeat's span would outgrow its source
- [ ] Tone audition uses the last strip-clicked note, else `melo_lowest_note` (28 with no song), never the cursor lane's note; ADSR field change emits a preview request; instrument preview walks the sweep in order (seam 5)
- [ ] Zero-tone library: load rejects empty tone list; Save, Save As and Save from song refuse; audition is a silent no-op
- [ ] Quality gate passes
