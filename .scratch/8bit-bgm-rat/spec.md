# Spec — 8bit-bgm-rat

Status: ready-for-agent
Supersedes: `8BIT_BGM_RAT_PLAN.md` (approved 2026-12-06) and `.scratch/shell-piano-strip/spec.md`
Related: `HANDOFF.md`

This is the single source of truth for the app. It carries the approved plan plus two later decisions: the shell piano strip, and no MIDI input in v1.

## Problem Statement

The 8bit BGM generator (`C:\development\github\8bit-bgm-generator`) produces a fixed eight-bar song from a seed and a set of library presets. Everything about a song is generated: the melody, the bass, the drums, the reverb layer. Its tracker counterpart (`C:\development\github\pyxel-tracker`) is the opposite: a low-level 16-step, four-lane editor with per-step tone, volume and gate, and no generator at all.

Neither tool covers the middle ground. The generator cannot be edited below the preset level, cannot make a song longer than eight bars, and cannot reuse a bar. The tracker cannot generate anything, has no library of presets or progressions, and stores a song as one long row list with no pattern reuse.

They also disagree on how a song is stored. Neither has a concept of a config that can be switched, shared, or protected from edits.

The user wants one tool that generates a starting point and then edits it at tracker resolution, with pattern-level reuse and a song length that is not hard-coded.

## Solution

A Rust TUI, `ratatui` + `crossterm`, that combines both.

- A song is a pool of 16-step pattern definitions plus an arrangement that references them by id. Editing a pattern updates every slot that references it.
- Generation runs the Python algorithm ported to Rust, generalized from eight fixed bars to 1..256, and splits the result into one-bar patterns, sharing bars the chord progression repeats and (optionally) bars with identical content.
- Every configurable data format — preset, chord progression, bass, drums, rhythm, tone, instrument — gets an editable page, held in a library that each song embeds; optional standalone templates can be saved and applied.
- Playback uses Pyxel's Rust core (`pyxel-core`) for its existing `music.json`-compatible compiler; the only export is `export/music.json`.
- A shell-level piano strip shows the five-octave keyboard, per-channel playback markers, note-range bars and drum abbreviations on every screen, and auditions notes on click.

## User Stories

### App and files

1. As a composer, I want to open the app in a folder and see the songs and configs that live there, so that I can work without a database or a project file.
2. As a composer, I want to create, open, save, save-as, rename and delete songs from one list, so that file management does not need an external tool.
3. As a composer, I want each song to embed the library it uses, so that the same song sounds the same on another machine with no sibling file.
4. As a composer, I want the built-in libraries compiled into the app, so that a new song or template never depends on a generated file.
5. As a composer, I want config templates saved from and applied to a song, so that I can reuse a library without coupling a song to a file.
6. As a composer, I want invalid files rejected with an error dialog and the current state left untouched, so that a bad file cannot corrupt what I am working on.
7. As a composer, I want every write to be atomic, so that a crash mid-save cannot truncate a song.
8. As a composer, I want quitting, opening, or creating with unsaved changes to prompt Save / Discard / Cancel, so that I cannot lose work by accident.

### Configs and libraries

9. As a composer, I want presets to bundle the generator's parameters, so that I can start a song from a known sound.
10. As a composer, I want chord progressions with up to 256 bars and repeat entries, so that long songs do not need the progression typed out in full.
11. As a composer, I want bass and drum patterns as 16-step rows with basic and final variants, so that bars 8 and later can sound different.
12. As a composer, I want rhythm patterns as 16-step onset grids, so that I can control melody phrasing.
13. As a composer, I want tones with wave, ADSR and vibrato, so that I can shape each lane's instrument.
14. As a composer, I want drum instruments with key, abbreviation, pitch sweep, decay, sustain and velocity, so that digit drum notes map to something meaningful.
15. As a composer, I want each library item addressed by a stable id, so that reordering a list does not break references.
16. As a composer, I want to add, copy, delete, reorder and rename library items, so that I can build a library that matches my taste.
17. As a composer, I want deleting a library item that the open song uses to be blocked with the list of references, so that I cannot silently break a pattern or generator setting.
18. As a composer, I want to reset a library to the built-ins, so that I have a recovery path from a bad edit.

### Patterns and arrangement

19. As a composer, I want a pattern to be exactly one bar of 16 steps with four channel lanes, so that the grid is predictable.
20. As a composer, I want the arrangement to reference patterns by id, so that editing a chorus bar changes every chorus.
21. As a composer, I want to duplicate a pattern into an independent copy, so that I can vary one bar without touching the others.
22. As a composer, I want to insert, duplicate, remove and reorder arrangement slots, so that I can restructure a song.
23. As a composer, I want pattern labels assigned by pool order, so that I can talk about "pattern A".
24. As a composer, I want deleting a referenced pattern to require confirmation and remove all its slots, so that dangling references cannot exist.
25. As a composer, I want a channel layout that keeps melody and bass always active and offers exactly the source's five optional combinations plus a bare two-channel one, so that generated songs match the source and I can also make one with nothing extra.
26. As a composer, I want a pattern to override the song's layout, so that one bar can add a lane the rest of the song does not have.
27. As a composer, I want per-step tempo, meter and step overrides that persist forward, so that the tracker's timing model is preserved.
28. As a composer, I want tempo, meter and step inherited values dimmed and explicit overrides bright, so that I can see what I actually changed.

### Generator

29. As a composer, I want generation seeded and reproducible, so that I can regenerate the same song or roll a new one.
30. As a composer, I want to generate any bar count from 1 to 256, so that song length is a setting rather than a constant.
31. As a composer, I want repeated chord-progression spans to become shared patterns, so that the arrangement reflects the progression's structure.
32. As a composer, I want optional sharing of accidentally identical bars, so that a song can stay compact without merging bars I wanted separate.
33. As a composer, I want to generate a single pattern into the current song, so that I can extend a song without regenerating it.
34. As a composer, I want to regenerate one pattern with a new seed or the same seed, so that I can retry a bar I dislike.
35. As a composer, I want generation to fail loudly rather than silently produce an invalid melody, so that I know when to retry with different settings.
36. As a composer, I want each generated pattern to carry its seed and parameters, so that regenerating it later uses the settings that produced it.
37. As a composer, I want applying a preset to leave my meter and step alone, so that a sound change does not change my song's timing.
38. As a composer, I want transposed generation to stay inside the playable range 0..59, so that no note is unplayable.

### Playback and export

39. As a composer, I want to play, stop, loop and play a slot range, so that I can audition part of a song.
40. As a composer, I want the playhead to follow per-step tempo overrides, so that the highlighted row matches what I hear.
41. As a composer, I want the app to keep working with no audio device, so that a headless machine can still edit and export.
42. As a composer, I want to export `export/music.json`, so that the song can be played by the Python app.
43. As a composer, I want export to refuse an empty song with an error naming what is missing, so that I do not write a useless file.
44. As a composer, I want export failures to keep the previous file, so that a failed export cannot destroy a good one.

### Shell and navigation

45. As a user, I want five tabs — Songs, Configs, Song, Library, Export — reachable with `[`/`]` (previous/next, wrapping), so that the app has one obvious structure and tabs need no function keys.
46. As a user, I want a status line showing the app name, the open document, dirty state, BPM/slot/step and audio state, so that I always know what I am editing.
47. As a user, I want a `?` help overlay, so that I can learn the keys without a manual.
48. As a user, I want key hints on the bottom row, so that the common keys are always visible.
49. As a user, I want the tracker, generator and help to fill the content area rather than the whole screen, so that the status line, tabs, piano strip and hints stay visible while I work.
50. As a user, I want a single-line text editor with standard keys for every field, so that editing a name feels normal.
51. As a user, I want every mouse-targetable element recorded each render pass, so that clicks always resolve to what is visible.
52. As a user, I want the keyboard to be sufficient for every edit and navigation action, so that mouse support is a convenience; note audition outside the tracker is the one mouse-only action.

### Piano strip

53. As a composer, I want a keyboard visible on every screen, so that I always have a reference for note names.
54. As a composer, I want the strip to stay visible while a modal is open, so that the modal does not cost me my reference point.
55. As a composer, I want the strip visible while the help overlay is open, so that learning keys does not hide the instrument.
56. As a composer, I want to see which note each pitched channel is currently playing, so that I can follow a song without reading the tracker grid.
57. As a composer, I want the playing note to stay marked after a short note ends, so that I can still tell what just sounded.
58. As a composer, I want no marker shown after a rest, so that silence is distinguishable from a held note.
59. As a composer, I want markers only for the pitched lanes the current layout activates, so that the strip does not claim a sub-melody or reverb layer that is not there.
60. As a composer, I want the melody note-range shown as a bar above the keys, so that I can see when a melody hugs the edge of its allowed range.
61. As a composer, I want the bass note-range shown as a second bar, so that the bass and melody ranges are comparable at a glance.
62. As a composer, I want the melody bar to follow the song's own generator settings and the bass bar the source's fixed bass range, so that the bars describe the song I actually have open.
63. As a composer, I want drum-pattern abbreviations on the strip and each labelled with its key, so that I can find the instrument the tracker's drum keys map to.
64. As a composer, I want the drum instrument used by the current step highlighted among those abbreviations, so that I can identify the pattern by ear and eye together.
65. As a keyboard player, I want to click a key to hear it, so that I can audition without leaving the screen I am on.
66. As a keyboard player, I want clicking a key to audition with the tone or instrument of the surface I am editing where one is selected, so that auditioning matches what I will write.
67. As a keyboard player, I want clicking a key never to write a note, so that a stray click cannot corrupt a pattern.
68. As a composer, I want to move the input octave with `Alt`+`Left`/`Right` or by clicking `<<`/`>>`, so that I can reach the full 0..59 range from the tracker's key row.
69. As a composer, I want the highlighted input band to be visible on the keyboard, so that I know which octaves the input keys will write into.
70. As a composer, I want the input octave to be one global persisted value, so that moving between screens or restarting does not silently change it.
71. As a composer, I want a dimmed `<<`/`>>` at the ends of the range, so that I know the shift will do nothing.
72. As a composer with no song open, I want the strip to still show keys, drum abbreviations and the melody bar from the built-in default preset, so that browsing a library is not done blind.
73. As a composer with no song open, I want channel markers hidden rather than stale, so that the strip never shows notes from a song that is not loaded.
74. As a composer, I want the strip to sit above the key hints, with both visible at the supported minimum size, so that the layout is stable and predictable.
75. As a composer on a small terminal, I want the hints, then the drum abbreviations, then the range bars to give up their space in that order, so that the keyboard and its two key rows are never lost.
76. As a user, I want clicks inside a modal never to reach the strip, so that the strip never swallows an edit.
77. As a user, I want the song's display name (its title when non-empty, else its filename) shown next to the strip, so that I know which song the markers belong to.
78. As a user, I want audition to be refused during any playback, so that previewing never disturbs playback.
79. As a user, I want an unreadable settings file to fall back to defaults silently, so that a corrupt preference never blocks startup.

### Tracker

80. As a tracker user, I want 16 step rows and the layout's four channel lanes with tone, volume, gate and note per lane, so that I can edit at the same resolution as the source tracker.
81. As a tracker user, I want note entry from the computer keyboard on a one-octave palette (`C F V G B N J M K , L .` = c..b), so that my source muscle memory carries over while `Alt`+`Left`/`Right` reaches the other octaves.
82. As a tracker user, I want `R`/`-` for rest, `Space` to clear the note field and move down, and `Backspace` to clear the lane cell, so that the source command keys are preserved.
83. As a tracker user, I want a tone editor on `Tab`, so that I can change tone parameters without leaving the pattern.
84. As a tracker user, I want parameter popups on `;` and `@`, so that rarely used fields do not clutter the grid.
85. As a tracker user, I want `Shift` range selection with copy, paste and transpose, so that I can move blocks of notes.
86. As a tracker user, I want `Ctrl+Z`/`Ctrl+Y` with a 100-snapshot cap, so that destructive edits are recoverable.
87. As a tracker user, I want the strip to echo the pitched note under my cursor, so that I can confirm a cell before writing it.
88. As a tracker user, I want exactly one piano on screen, so that there is no ambiguity about which one is authoritative.
89. As a tracker user, I want each ADSR change to re-audition the tone, so that the tone editor is not silent.
90. As a tracker user, I want to enter notes with the computer keyboard only, so that the app has no hardware dependency.

### Safety and testability

91. As an implementing agent, I want the strip's geometry and hit-testing to be pure functions, so that the layout can be tested without a terminal.
92. As an implementing agent, I want the set of screens that must show the strip to be a registry, so that a new screen cannot ship without it.
93. As an implementing agent, I want the compiler's output checked against the Python implementation on a fixture, so that `music.json` stays compatible.
94. As an implementing agent, I want generation to be deterministic for a seed, so that regeneration is reproducible in tests.

## Implementation Decisions

### File model

Four kinds of file, all in the process working directory:

- Song: `<name>.bgmrat` — self-contained: metadata, generator settings, the whole library, patterns, arrangement.
- Config template: `<name>.bgmrat-config` — an optional standalone copy of the library. Nothing is reserved or read-only, and no song references a template.
- Settings: `.bgmrat-settings` — app-level preferences (input octave only). Never a song, never a template.
- Export: `export/music.json` only.

A new song or template starts from the built-in libraries, which are compiled into the binary; there is no `default.bgmrat-config` on disk.

Writes are atomic: write `<path>.tmp`, then rename. The settings path is injectable in the app constructor so tests do not need a process-wide `chdir`.

No MIDI input in this version: no `midir` dependency, no port opened, no MIDI note/velocity/device state in the app. Note entry is the computer keyboard and the strip's mouse audition only. MIDI *output* is also out: the only export is `music.json`.

#### Library bundle

The same object shape appears in two places: as the `libraries` member of a song file (no wrapper), and as a standalone template file:

```json
{
  "format": "8bit-bgm-rat-config",
  "version": 1,
  "libraries": {
    "presets": [ ... ],
    "chords": [ ... ],
    "bass": [ ... ],
    "drums": [ ... ],
    "rhythms": [ ... ],
    "tones": [ ... ],
    "instruments": [ ... ]
  }
}
```

A template is a copy-in/copy-out convenience: `Apply to song` validates the song's references against the template and then replaces the song's library, and `Save from song` writes the song's library out. Nothing links a song to a template after that.

Library items are addressed by stable `u32` ids. New items get `max(id)+1`; reorder never changes ids. All references use ids (except drum-note keys). The built-in libraries assign ids `0..n-1` in source order.

**Preset**

```json
{
  "id": 0, "name": "Preset 1", "speed": 216, "chord": 0, "bass": 4,
  "bass_quantize": 14, "drums": 4, "melo_tone": 11, "sub_tone": 11,
  "melo_lowest_note": 28, "melo_density": 2, "melo_use16": true,
  "layout": { "sub": true, "drums": true, "reverb": false }
}
```

`speed` is the source raw tempo; displayed BPM = `28800 // speed` (integer division). `melo_tone`/`sub_tone` are tone ids, not candidate indices. `layout` is the channel layout. Presets carry no meter or step: applying a preset leaves the song's meter/step unchanged.

**Chord progression**

```json
{
  "id": 0, "name": "I - VIIb", "bars": 8,
  "entries": [
    { "loc": 0, "notes": "209019030909" },
    { "loc": 16, "repeat": 0 }
  ]
}
```

`bars` 1..=256; at least one entry; every `loc < bars * 16`; entries sorted and unique by `loc`. The first entry's chord is in force from song step 0 even when its `loc` > 0: the source's `get_chord` falls back to entry 0 for any step before the very first entry's absolute `loc`, so a progression never has a chordless prefix. `notes` is exactly 12 chars, one cell per semitone above the chord's base octave; the digit is a **role**, not a pitch class: `0` unused, `1` required chord tone, `2` root/bass note, `3` chord tone, `9` extension (non-essential). The voicing is built by repeating the 12-cell mask upward from note `12 + transpose`, so one mask covers the whole melody range. `base` selects the roman numeral and the bass note: the optional `base` field when present, otherwise the last cell holding `2`, or `0` when no cell holds `2` (the source's fallback). A `notes` entry must carry at least one `1` or `3` cell; `get_target_note` accepts only `[1, 3]` when the chord is `no_root` or the step is the first in a chord (`first_in_chord`), so a mask without one has no eligible leap target and the rejection loop never ends, and a `0`-only mask also never terminates `make_chord_notes`. A `1`/`3` cell bounds both loops. `first_in_chord` is set at every chord change and cleared only by `put_melody`; `put_submelody` leaves it set, so the sub-lane pass stays restricted. `no_root` means more than three cells are `1`/`2`/`3`. `repeat` is an earlier entry index (strictly less than the entry's index; repeats inherit `base` and copy the referenced span's notes). A `repeat` entry must start on a bar boundary (`loc % 16 == 0`), its span length must equal the referenced span's length, and both the repeat span and its source span must be whole bars (`loc % 16 == 0`, length a multiple of 16); these are load errors. Built-in progressions pass. This keeps the one-bar pattern model honest: pattern splitting copies a whole source bar, so a half-bar repeat would copy the wrong notes. A `repeat` entry carries no mask: it inherits the target's mask and `base`, and anything that needs a mask (the one-bar entry selector, `chord_spans`) resolves it to the target's. Entry kind is exactly one of `notes` or `repeat`.

**Chord shape (in-memory).** A `notes` entry parses at load into `ChordShape { roles: [Role; 12], root: u8 }`, with `Role = Unused | Required | Tone | Root | Extension` mapping the digits `0 / 1 / 3 / 2 / 9`; the array index is the semitone above the base octave. Generation and the editor consume `ChordShape`; the 12-char string is produced only by the serializer. The optional `base` field is `0..=11` and its cell must be `Required`, `Root` or `Tone`; when present it overrides the derived rule, when absent the last `2` cell decides, and with no `2` cell the root is `0` (the source's base default). `root` drives the roman numeral and seeds the bass note, which the generator folds into the bass register and adjusts to a chord tone (see Algorithm); a true inversion (root ≠ bass) is out of scope. `no_root` is derived from the role counts, and the required set is the `Required` cells.

**Derived chord label (display only).** From `root` and the `{Required, Root, Tone}` pitch classes: the roman numeral `CHORD_NUMERALS[root]`, plus `m` when `(root + 3) % 12` is one of those pitch classes; and a note-name label with quality from the intervals above the root — maj `(4,7)`, min `(3,7)`, dim `(3,6)`, aug `(4,8)`, 7 `(4,7,10)`, maj7 `(4,7,11)`, min7 `(3,7,10)`, m7b5 `(3,6,10)`, dim7 `(3,6,9)`, sus2 `(2,7)`, sus4 `(5,7)`; any other set lists its intervals, e.g. `C (0,3,7)`. Extension cells never change the label. The label is never persisted and never validated against.

**Bass pattern**: exactly 16 cells; `null` = hold, `0` = rest, `1`..`4` = degree (fifth, root+octave, fifth+octave, root+2 octaves). Fields `name`, `basic` and `final`.

**Drum pattern**: exactly 16 cells; `null` = hold, hex `1`..`9` and `a`..`f` = instrument key. There is no rest cell — the source has none — and every non-`null` cell must match an instrument `key` or the pattern is invalid. Fields `name`, `basic` and `final`.

**Rhythm**: `{ "id": 0, "name": "Rhythm 1", "steps": [ ... ] }` with exactly 16 cells; `0` = onset, `null` = hold, `-1` = rest. Eleven built-in rhythms use `-1`, so the cell is three-way (`Hold` / `Onset` / `Rest`), not `Option<()>`. A rhythm whose first cell is `null` is invalid for generation, and saving is refused when no rhythm in the library starts with an onset, because the redraw loop would never terminate. The converter truncates or pads each raw array to 16 cells; the one 17-cell built-in (`rhythm.json` index 10) loses a trailing `null`.

**Tone**

```json
{
  "id": 0, "name": "pure triangle", "wave": "T",
  "attack": 0, "decay": 0, "sustain": 100, "release": 0, "vibrato": 0
}
```

`wave` is `"P"`, `"S"`, `"T"`, or `"N"`. attack/decay/release/vibrato 0..=240; sustain 0..=100.

**Instrument**

```json
{
  "id": 0, "key": 1, "abbr": "BD", "name": "Bass Drum", "wave": "N",
  "notes": [36, 24], "decay": 8, "sustain": 0, "velocity": 100
}
```

`key` 1..=15 as a JSON number; drum-note cells address it with one lowercase hex digit (`":1"`..`":9"`, `":a"`..`":f"`), and every surface displays the key uppercase (`1`-`9`, `A`-`F`). `notes` is the pitch-sweep sequence, indexed by the hit's tick number: tick `N` uses `notes[min(N, len - 1)]`, so each pitch lasts one compiled tick (1/120 s at the fixed compiled speed 1), the last pitch repeats for the remaining ticks of the sounding window (`step ticks × steps-until-the-next-note × gate`), and the counter restarts at each new hit while continuing through hold steps; decay and sustain shape the per-tick volume, never the pitch timing, and there is no rate field — the tempo supplies it. Every pitch is `0..=59` (the same range as a step note) and at least one is required; `velocity` 0..=100; `decay` 0..=240 and `sustain` 0..=100 (the same ranges as a tone's fields). On a drum hit the instrument supplies its wave, pitch sweep, decay, sustain and velocity; attack, release and vibrato still come from the lane's tone.

#### Song file

```json
{
  "format": "8bit-bgm-rat-song",
  "version": 1,
  "libraries": { "presets": [ ... ], "chords": [ ... ], "bass": [ ... ], "drums": [ ... ], "rhythms": [ ... ], "tones": [ ... ], "instruments": [ ... ] },
  "metadata": { "title": "Demo", "author": "", "notes": "" },
  "generator": {
    "preset": 0, "seed": 123456789, "bars": 8, "share_identical": true,
    "speed": 240, "meter": { "num": 4, "den": 4 }, "step": 16,
    "chord": 0, "bass": 4, "bass_quantize": 14, "drums": 4,
    "melo_tone": 11, "sub_tone": 11, "melo_lowest_note": 28,
    "melo_density": 2, "melo_use16": true, "transpose": 0,
    "layout": { "sub": true, "drums": true, "reverb": false }
  },
  "patterns": [ ... ],
  "arrangement": [0, 0, 1, 2],
  "playback": { "loop": true, "play_start": 0, "play_end": 3 }
}
```

`libraries` is the song's own complete copy of the library bundle in the shape defined above; every id resolves inside it, so a song file is self-contained and needs no sibling file. `generator.preset` is the last applied preset id, or `null` once any generator field is edited manually; it is a UI shortcut, not used by the algorithm. `generator.speed` is the song default raw tempo; `generator.meter` and `generator.step` are the song default meter and step note. `bars` is the generation length (1..=256), not the arrangement length. `arrangement` is an ordered list of pattern ids and may be any length, including zero. `play_start`/`play_end` index arrangement slots; `0 <= start <= end < len` when non-empty, and both are `0` when empty.

**Pattern**

```json
{
  "id": 0, "name": "Verse",
  "chord_spans": [ { "loc": 0, "notes": "209019030909" } ],
  "layout": null,
  "origin": { "seed": 123456789, "params": { ... } },
  "steps": [ ... 16 step objects ... ]
}
```

`id` is unique within the song, `u64`. `chord_spans` records the bar's chord context: a list sorted by `loc`, each item `{ "loc": 0..=15, "notes": "<12-char mask>", "base": <0..=11, optional> }`; `base` is copied from the chord entry that produced the span so regeneration and the header numeral keep the same root. A non-empty list always starts at `loc 0` with the chord in force at the bar's first step — including a chord whose span began in an earlier bar — and later items mark chord changes inside the bar. One chord per bar is the single-span case; a fully manual pattern has `[]`. Every `notes` mask in `chord_spans` must carry at least one `1` or `3` cell, like a progression entry — `get_target_note` accepts only `[1, 3]` when the chord is `no_root` or the step is the first in a chord, so a mask without one has no eligible leap target and retries forever, and a `0`-only mask also never terminates `make_chord_notes`. The `1`/`3` cell also guarantees `make_chord_notes` reaches its first note, which starts the 16-semitone window. Chord expansion still carries a termination guard: the ported `make_chord_notes` stops at the window even when no eligible note is found; it is defensive and cannot fire for a validated mask. This is the source's per-step chord lookup compressed to one bar, which the built-ins need: progressions 0, 2, 4, 5 and 6 start chords at steps 56, 104, 120 or 124. `layout` is `null` (use the song default) or a channel layout. `origin` is optional provenance for regeneration: the seed and a full copy of the generator settings used. Pattern labels are derived at runtime from pool order: `A`..`Z`, then `AA`, `AB`, … Exactly 16 steps.

**Step**

```json
{
  "speed": null, "meter": null, "step": null,
  "melody": { "note": 36, "tone": 0, "volume": 6, "gate": 14 },
  "bass": { "note": null, "tone": 7, "volume": 7, "gate": 14 },
  "sub": { "note": null },
  "drums": { "note": ":1" },
  "reverb": { "note": null }
}
```

All five lane objects exist on every step; only the lanes active under the effective layout are played, and the rest are preserved for a later layout change. The lane's channel index is derived from the layout, not from the object's position.

`speed` overrides the song raw tempo; `meter` is `{ "num": 4, "den": 4 }`; `step` is the step-note denominator. Allowed meters: 1/8, 1/4, 3/8, 2/4, 5/8, 3/4, 7/8, 4/4, 5/4. Allowed step denominators: 4, 6, 8, 12, 16, 24, 48. `null`/omitted tempo fields mean inherit.

Lane object fields: `note` is `null` (or omitted) = continue/sustain, `-1` = rest, `0..59` = pitch, `":1"..":9"` and `":a"..":f"` (hex) = drum key; the serializer always writes `note` on every lane object (`null` for a hold), never omits the key, so save/load round-trips are stable. `tone` omitted = inherit, otherwise a tone id; `volume` omitted = inherit, 1..=7; `gate` omitted = inherit, 1..=16. A generated pattern sets tone/volume/gate on step 0 for every active lane, so it is self-contained. Compiler state is one cumulative lane state across the whole flattened arrangement timeline: it is not reset at pattern boundaries while the effective layout is unchanged, so a step that omits a control inherits the last value from any earlier slot, not the compiler's initial state. A layout change resets the four channel states to the initial state (tone 0, volume 7, gate 16, quantize 1.0, note rest) before the new pattern's step-0 controls apply. A manually created empty pattern's step 0 has no lane controls and therefore inherits whatever preceded that slot — the initial state (tone 0, volume 7, gate 16, `quantize` 1.0) only for slot 0 or a pool preview; the tracker shows the inherited values dimmed. The song itself has no per-lane defaults.

Generator and song field validation: `bars` 1..=256; `generator.speed` from the source's tempo list {360,312,276,240,216,192,168,156} (this list applies to the song default only — a step `speed` override is any 120..=432 value, since the tracker's BPM control is a clamped ±8 range); `bass_quantize` ∈ {12,13,14,15}; `melo_lowest_note` ∈ 28..=33; `melo_density` ∈ {0,2,4}; `transpose` ∈ -5..=6 (the source draws twelve buttons at `i-5` for `i` 0..11); `seed` any `u64`. Every referenced preset, tone, chord, bass, drum and instrument id must resolve in the document's own `libraries` (the song's, or a template's), and every `":n"` drum key must match an instrument `key`; a dangling id or unmatched drum key is a validation error. Rhythms are sampled from the whole library and are never referenced by id.

### Patterns, channels, tempo

- One pattern = one bar = 16 steps × four channel lanes. The compiled output is four channels; which named lanes fill them comes from the effective layout (melody and bass always, plus up to two of sub/drums/reverb). A step therefore stores all five named lane objects so that data survives a layout change, but only the lanes the layout activates are played. The tracker always draws four columns: the active lanes first, in the fixed order `sub`, `drums`, `reverb`, then inactive lanes in that same order while columns remain, dimmed and editable but not played. So a `{sub,drums}` pattern shows melody, bass, sub, drums; a `{reverb}` pattern shows melody, bass, reverb, then dimmed sub; an all-false layout shows melody, bass, then dimmed sub and drums. With five named lanes and four columns exactly one lane has no column in any layout; stale data in a visible inactive lane is reachable and clearable, and the remaining lane is reached by changing the pattern's layout override.
- The arrangement stores references. Editing a pattern changes every slot that references it.
- `Copy to new pattern` duplicates the step data into a new id; `Duplicate slot` adds another reference.
- Deleting a referenced pattern requires confirmation and removes all its arrangement slots.
- Channel layout is hybrid: song default `generator.layout`; a pattern may override with `layout`. `melody` and `bass` are always active. The optional flags form exactly six combinations: the source's five — `{reverb}`, `{drums}`, `{sub}`, `{sub,drums}`, `{reverb,drums}` — plus a bare `none` that the source cannot produce. `sub` with `reverb` is never valid, because the ported generator is an `elif` chain. `sub`+`reverb` together is not a valid layout and is rejected by validation.
- Lane order is positional and derived from the effective layout: channel 0 is melody, channel 1 is bass, then the active optional lanes in the fixed order `sub`, `drums`, `reverb`. So `{sub,drums}` gives sub=2 drums=3; `{drums,reverb}` gives drums=2 reverb=3. This reproduces the source's channel assignments exactly and is the only lane mapping.
- Original layouts map as: melody+reverb+bass → `{reverb:true}`; melody+bass+drums → `{drums:true}`; melody+bass+sub → `{sub:true}`; melody+bass+sub+drums → `{sub:true,drums:true}`; melody+bass+reverb+drums → `{reverb:true,drums:true}`; new 2-channel → all false.
- Reverb is generated as the melody shifted one step forward at volume 2, gate 14, same tone as melody; its lane is editable. The shift happens over the full song timeline before pattern splitting, so it wraps across bar boundaries exactly as in the source (over `total_len`), not inside each bar.
- Song defaults: `generator.speed`, meter 4/4, step 1/16. Any step may override `speed`, `meter` or `step`; values persist forward until changed, across pattern boundaries as in the compiler, tracker-style.
- A pattern is always a 16-step grid, and generation always builds 16-step patterns. Meter is display/bar-line only; step controls row duration. Changing the song default step or a step override changes timing, not the 16-step structure.
- The tracker shows inherited values dim and explicit changes bright.

### Storage behaviour

**Loading.** Song and template JSON is parsed and validated before mutating app state. Invalid format/version, duplicate library ids, duplicate pattern ids, duplicate instrument keys, dangling references, out-of-range values, wrong list lengths, invalid meters/steps, a layout with more than two optional lanes or with both `sub` and `reverb` set, a progression with no entries, duplicate/unsorted chord entry locs, a chord `base` outside `0..=11` or on a cell that is not `Required`, `Root` or `Tone`, a `notes` entry with no `1` or `3` cell, a `repeat` entry that is not bar-aligned (`loc % 16 != 0`), whose span or source span is not whole bars, whose span length differs from its source span's, or whose index is not strictly earlier than the entry's (`repeat >= entry index` or `repeat < 0`), an instrument with an empty `notes` sweep, or a pattern `chord_spans` list that is unsorted, has `loc >= 16`, repeats a `loc`, does not start at `loc 0` when non-empty, carries a mask with no `1` or `3` cell, or carries a `base` outside `0..=11` or on a cell that is not `Required`, `Root` or `Tone`, or a `":n"` drum key with no matching instrument → error dialog; current state remains.

A song carries its whole library, so opening one has no external dependency, no config to activate and no missing-file fallback. A template is only read when `Apply to song` or `Save from song` uses it, and it never changes a song by itself.

**Saving.** One dirty flag: every edit — song fields, patterns and library items — sets `song_dirty`.

`Save` writes the open song, its library included, as one atomic write; `Save As` writes it under a new name. Templates are never dirty and are never written implicitly: `Save from song` (Configs tab) writes the song's current library to a `<name>.bgmrat-config` file, and `Apply to song` validates the song's references against the template, then replaces the song's library with the template's, marks the song dirty and is undoable as one song edit. A failed write keeps the dirty flag and reports the error.

Undo is song-snapshot based and covers the whole song, its embedded library included. Quitting or switching songs with unsaved changes prompts Save / Discard / Cancel.

**Templates.** The Configs tab treats `<name>.bgmrat-config` as an ordinary file: New (built-ins), Save from song, Apply to song, Rename, Delete with a plain confirmation, Refresh. No filename is reserved, nothing is read-only, no template is ever opened as a document, and deleting a template can never affect a song. `Apply to song` validates the open song's references against the template before replacing: every `generator` id (`preset`, `chord`, `bass`, `drums`, `melo_tone`, `sub_tone`), every pattern lane tone id and `":n"` drum key, every `origin.params` field, and every library preset's own `chord`/`bass`/`drums`/`melo_tone`/`sub_tone` reference. If anything is missing, it refuses with an error naming the missing ids/keys and leaves the song untouched; on success it replaces the library, marks the song dirty and is undoable as one song edit.

**Library deletion / reset.** Deleting a library item checks only the open song. An item is blocked when it is used by a pattern lane step (a tone id, or a drum key resolved through the instruments), by the generator settings (chord, bass, drum, preset and tone ids, including the same fields inside `origin.params`), by any library drum pattern's instrument keys (deleting an instrument that a `drums` pattern's digit names), or by any library preset's `chord`/`bass`/`drums`/`melo_tone`/`sub_tone` reference (deleting a tone, chord, bass or drum pattern a preset names); the dialog names the referencing patterns, presets, fields or drum patterns. Rhythms are never referenced, so deleting one is allowed and changes only future generations; an empty rhythm library is a generation error (`NoValidRhythm`). There is no cross-file scan. Reset library to built-ins is an id-stable merge: built-in items are restored at their built-in ids `0..n-1` (overwriting edits to those ids), custom items with ids `>= n` are kept, and reset is never blocked. Instruments are addressed by key rather than id, so a restored built-in whose source key is already held by a kept custom instrument takes the smallest free key instead; no key is duplicated and existing drum cells keep addressing the same instrument.

### Generator

A direct Rust port of `C:\development\github\8bit-bgm-generator\src\generator.py`, with the changes listed here. Preserve the Python control flow and helper semantics unless a change is named. Port these functions: `set_chord_lists`, `make_chord_notes`, `copy_repeat_notes`; `generate_music` → `generate_song`; `generate_melody`, `regenerate_melody`; `generate_sub_melody`, `repair_sub_chord_tones`, `add_sub_note`; `get_melody_note`, `get_next_melody_note`, `find_sub_note`; `get_rhythm_set`, `has_16th_note`; `get_next_notes`, `check_melody`, `get_chord`, `get_target_note`; `put_melody`, `put_submelody`, `search_downer_note`, `get_subnotes`; the bass/drum loops from `generate_music`; and `sounds.compile`/`putNotes` into the compiler module.

Use `Xoshiro256StarStar` seeded by `u64`; map `px.rndi(a,b)` to `rng.random_range(a..=b)`. Preserve every draw site and its guards, not just the order: `get_next_notes` draws `rndi(0,1)` when `cnt` is non-zero and before the `not is_sub` test, so the sub lane consumes that draw and then takes the same-note path; `get_target_note` draws before the eligibility test and again on rejection; the octave-probability draw also happens before its `not is_sub` test; some early returns draw nothing. Hoisting a condition across a draw, or pre-filtering candidates, shifts the whole stream. Exact output parity with the Python RNG is not required; deterministic parity with the same seed in Rust is required.

Preserve these source constants: `BASE_HIGHEST_NOTE = 26`, `SUBMELODY_DIFF = 0`, `SUB_RHYTHM = [0, None, 0, None, 0, None, 0, None, 0, None, 0, None, 0, None, 0, None]`, `NOTE_RANGE_MIN = 0`, `NOTE_RANGE_MAX = 59`, the source `list_tones` tone-id mapping `[11,8,2,10,6,4]`, `CHORD_NUMERALS = [I, IIb, II, IIIb, III, IV, Vb, V, VIb, VI, VIIb, VII]`, and the note names `c, c#, d, d#, e, f, f#, g, g#, a, a#, b` used by the derived chord label and the strip.

**N-bar changes.** Replace `BARS_NUMBERS = 8` with `settings.bars` (1..=256); `total_len = bars * 16`. Build chord spans for the full song: for each cycle `c` and progression entry `e`, absolute `loc = c * progression.bars * 16 + e.loc`; each span runs from its `loc` to the next entry's absolute `loc`, or song end; the progression's first entry back-fills only the song start: when `entries[0].loc > 0` the first span begins at step 0 (the source's `get_chord` fall-back to entry 0), and every later cycle's first span begins at its own absolute `loc`, so a cycle's last span extends across the cycle boundary until the next cycle's first entry (no per-cycle reset); resolve `repeat` to the source entry in the same cycle (`loc = c * progression.bars * 16 + entries[e.repeat].loc`); ignore entries beyond song end, with the final span extending to `bars * 16`.

**Drums.** Each step picks `basic` when `bar % 4 < 3`, else `final`; the source recomputes a repeat bar's drums from that bar's own `bar % 4` class, while the port copies the source bar's drums as part of whole-pattern sharing, so repeated bars differ when the classes differ (a deliberate divergence). `0` → `null` hold, digit → `":d"`. On a drum hit the instrument supplies its wave, pitch-sweep list, decay, sustain and velocity; attack, release and vibrato still come from the lane's tone, so an instrument is not a full tone replacement.

**Bass.** For each step, pick `basic` while `loc // 16 < 7` (bar index 0..6) and `final` from bar 7 onward — the source's rule, so a song shorter than 8 bars is all `basic` and every bar from the 8th is `final`; a `repeat` span copies the source step's bass note. `.` → hold, `0` → rest, digit `d` → `base_root = 12 + transpose + root`, folded by `-12` while `base_root + 24 > BASE_HIGHEST_NOTE` (`BASE_HIGHEST_NOTE` is the source's `base_highest_note` parameter, 26), then `base_root + {1:7, 2:12, 3:19, 4:24}[d]`, adjusted by trying the seven offsets `[0,-1,1,-2,2,-3,3]` in order until `(note - transpose) % 12` is a `1`/`2`/`3` cell; if none matches, generation fails with a named `GeneratorError::NoValidBass` naming the offending chord, bar and degree and leaves existing song data untouched. A valid mask can have no such cell within ±3 of `base_root + degree`, so the source's unbounded retry is not ported. A computed value below `-1` is clamped to `-1`; the source would emit a negative note that compiles as an `r` token with non-zero volume, and clamping is the deliberate fix.

**Rhythm sets.** Each bar draws its own pattern with `rndi(0, len-1)`; a draw is rejected when `use16` is false and the pattern has a 16th note (`has_16th_note` means two consecutive `0` cells) or when its first cell is `null`. When `use16` is true the whole multi-bar set is redrawn until a 16th-note-bearing pattern has been drawn; the source sets `used16` as soon as such a pattern is drawn, before retrying a null-first pattern, so the guarantee is that one was drawn, not that one was accepted. `results` is not cleared between attempts, so a retry appends another batch at the same locs; two `(total_len, -1)` sentinels are appended at the end. The five candidate sets are sorted by entry count after this, and `melo_density` selects index 0, 2 or 4. Cap the per-bar draw loop and the whole-set redraw at 1,000 iterations each and return `GeneratorError::NoValidRhythm` on exhaustion, so a library with no usable rhythm cannot hang the generator.

**Melody validation.** `check_melody` walks every step; when the chord index advances it rejects the previous span if any required pitch class is still missing, then loads the new span's `Required` set. Every pitch class the span's mask marks `1` must appear in the melody or the sub lane; a class the sub lane supplies counts. Because it fires only on a change, the final span is never validated, and a `repeat` span has no candidate list so it is not validated either; `repair_sub_chord_tones` is best-effort and may leave a required tone unplaced. Port exactly this: retry the whole melody until `check_melody` returns true, then `GeneratorError::NoValidMelody` after 10,000 attempts and leave existing song data untouched.

**Chord candidates.** For a span, walk semitones from `12 + transpose` upward, emit every `1`/`2`/`3`/`9` cell only once the note reaches `melo_lowest_note` (plus `SUBMELODY_DIFF` when the sub lane is active), and stop after the first emitted note + 15 semitones (the source's 16-semitone window, `note_highest = first + 15`, inclusive). The source's `while True` only breaks once a note is found, so the port must also stop at the window's end when no eligible cell exists (load validation guarantees every accepted mask has a `1` or `3` cell, so the guard is defensive and cannot fire for a legal mask); an empty candidate list is then a generation error, not a hang. Indexing and random ranges use that truncated list.

**Sub lane.** The melody pass also writes the sub lane: every melody note set calls `put_submelody`, which derives a harmony note per step (`search_downer_note`). `generate_sub_melody` then only fills gaps where `loc - prev_note_loc >= 4` and `loc % 4 == 0` (quarter-note-aligned gaps). Port both passes. `get_subnotes` scans backward at most `total_len` steps; if no master melody note and no bass note exists in that window, skip that sub placement instead of looping forever. If the sub candidate list is empty, do not call `rndi(0, len-1)` — return no note and skip the placement. The "do not build the sub lane on empty data" rule is therefore enforced, not advisory; the existing `NoValidMelody` retry cap remains the outer guard. Keep `put_submelody`'s duplicate test `abs(subnote > master_note) < 3` verbatim even though `abs(bool)` makes it always true; "fixing" it changes every generated sub line.

**Pattern splitting.** Generate one complete song first, then split:

0. The generator writes internal rows `Row { speed, meter, step, lanes: [LaneRow; 4] }`, where `LaneRow { tone, volume, gate, note }` uses the source semantics. `rows_to_steps` groups 16 rows per bar and emits lane control fields and timing overrides only when they change from the inherited song/previous step, except that step 0 always emits tone/volume/gate for active lanes so generated patterns are self-contained. Generated rows use the effective generator values, not hardcoded 4/4 and 1/16: `speed = generator.speed` (or the form's tempo for Generate song), `beat = num * 48 / den` from the meter, and `tick = 48 / step_den`. For Generate song the form values are committed to `generator`, so generated patterns inherit them and need no step-0 timing override at the default; for Generate pattern the form's meter, step and speed are written as the new pattern's step-0 timing overrides when they differ from the song defaults.
1. Build `bar_source: Vec<Option<usize>>` from chord spans with `repeat`: every bar in a repeated span maps to the corresponding bar in the source span.
2. For every bar in a repeated span, copy every active lane (melody, bass, and whichever of sub/drums/reverb the layout enables) from the source bar before splitting. This deliberately makes the whole pattern shared, including drums; the source instead recomputes drums from each repeat bar's own `bar % 4` class, so a repeated bar can differ from the reference when the classes differ (a deliberate divergence).
3. Compute a canonical hash of each bar's 16 steps after all values are resolved, including inherited lane controls, notes, and the bar's `chord_spans` and effective layout, so bars with equal steps but different chord contexts never merge.
4. Assign pattern ids: if `bar_source[b]` is `Some(src)`, reuse the id assigned to `src`; else if `share_identical` and a previous bar has the same hash, reuse that id; else create a new pattern definition from the bar.
5. Arrangement = one slot per bar, in order. Pattern labels are assigned by first appearance.
6. Each created pattern stores `chord_spans` — the bar's chord contexts, first at `loc 0` and a further item at each mid-bar change, with `notes` already resolved so repeat spans regenerate from what was stored — and `layout: null` so the song default applies while `origin.params` keeps the layout used at generation time, `origin.seed = song_seed ^ (bar as u64).wrapping_mul(0x9E3779B97F4A7C15)`, and `origin.params` as a full copy of the generator settings used.
7. Explicit repeats are always shared even when `share_identical` is off; `share_identical` only controls accidental identical bars.

Generated song patterns write step-0 lane controls with the same tone-id fallbacks as Generate pattern: melody tone id `melo_tone`, bass tone id 7 when the library contains it else the first tone id, sub tone id `sub_tone`, drums tone id 15 when present else the first tone id, and the reverb lane uses the melody tone. An empty tone library fails song generation with `GeneratorError::NoTone`.

**Generate pattern (one bar).** Inputs: the song's library, generator settings, the selected pattern chord (progression id + entry index, default entry 0), effective layout, seed. The selected entry produces a single span at `loc 0` carrying the entry's `notes` and `base`; if the selected entry is a `repeat`, it resolves to its target's mask and base first (a repeat carries none of its own), and the pattern's stored span holds the resolved mask. The resulting pattern stores `chord_spans` with that one item. The effective layout is the caller's chosen layout; the new pattern stores `layout: Some(chosen)` and keeps that layout in `origin.params`, so playback and regeneration use the layout that produced it. The form's meter, step and speed are written as the new pattern's step-0 timing overrides when they differ from the song defaults. Run the ported algorithm with `bars = 1` and `total_len = 16`, so every bar-index rule evaluates at bar 0: bass uses `basic`, drums use `basic`, drum hits take volume 5 and gate 15, and the rhythm set is drawn for one bar (the 16th-note redraw and its sentinels use `total_len = 16`). Generate melody for the 16 steps through the retry loop until `check_melody` passes (for a single span it validates nothing); generate sub if `layout.sub` and repair chord tones; generate drums if `layout.drums`; generate reverb if `layout.reverb`, as the melody shifted one step with step 0 wrapping to the bar's step 15. Because the generator's `elif` chain cannot produce `sub` and `reverb` together, that layout is rejected before generation. Fill step 0 lane controls: melody tone id `melo_tone`/volume 6/gate 14; bass tone id 7 when the library contains it, otherwise the first tone id, volume 7/gate `bass_quantize`; sub tone id `sub_tone`/volume 4/gate 15; drums tone id 15 when present, otherwise the first tone id (never omitted — the generated pattern is self-contained); reverb melody tone/volume 2/gate 14. If the library has no tones at all, generation fails with `GeneratorError::NoTone` rather than emitting a dangling tone id. The new pattern stores `origin.seed` = the seed used and `origin.params` = a full copy of the generator settings. Return it; append it to the pool and insert a reference in the arrangement after the current slot.

**Regenerate selected pattern.** Regenerate is a fresh deterministic one-bar generation from the pattern's stored `chord_spans` and `origin.params`; a split bar came from the whole-song RNG stream and cannot be reproduced by one-bar generation, so regeneration is not claimed to reproduce the original split steps. Use `origin.params` and `chord_spans`; if `chord_spans` is empty, use a single span at `loc 0` from the first entry of the song's current chord progression (`generator.chord`), resolving a `repeat` as usual, before one-bar generation. If `origin` is absent, create it from the current generator settings before regenerating (`origin.seed = generator.seed`, `origin.params` = current settings, a settings snapshot with no bar field), persist it, then apply the seed rule. New seed = `origin.seed.wrapping_add(1)` for `Ctrl+R`; `Ctrl+Shift+R` reuses the exact seed. One-bar generation from the stored spans and params is deterministic, so regenerating again with the same seed reproduces the previous one-bar result. Never re-resolve a `repeat`. Run one-bar generation with the effective layout — the pattern's own `layout` when it is `Some`, otherwise `origin.params.layout`, else the song default; on success replace the pattern steps in place (all references update) and update `origin.seed` to the new seed; on failure keep the old pattern and show an error. `Ctrl+Shift+R` on a split pattern therefore produces a fresh one-bar pattern the first time; that is intentional. The generator overlay's density, use-16ths and lowest-note fields override `origin.params` for a regeneration when the overlay targets this pattern; on success the effective values are written back to `origin.params`. Regeneration always re-rolls the melody; the source's Bass Only and Instrumentation Only keep-melody modes are replaced by Rebuild accompaniment.

**Rebuild accompaniment.** `Ctrl+B` in the tracker (also an action in the generator overlay) keeps every existing melody step and re-rolls only the accompaniment: bass, drums, and the sub lane when the effective layout enables it. The reverb lane, when enabled, is recomputed from the kept melody (melody shifted one step, volume 2, gate 14, same tone) — it is a function of the melody, never rolled independently, so an edited melody gets a fresh reverb lane. It is refused with an error when the pattern has no melody. Resolve spans and origin as Regenerate does, use seed `origin.seed.wrapping_add(1)`, and on success replace only the non-melody lanes in place, updating `origin.seed` and the effective `origin.params`; on failure keep the old pattern. The source's bass-only regeneration reuses the stored sub lane; re-rolling it here is a deliberate divergence.

**Defaults.** Copy the source defaults: `generator.json` (8 `preset`, 24 `chords`, 8 `base`, 8 `drums`), `rhythm.json` (63), `tones.json` (16), `patterns.json` (6 instruments). Convert at startup:

- `preset` → `presets`: add `id` (source order) and `name` (`Preset 1`…); rename `base` → `bass` and `base_quantize` → `bass_quantize`; `instrumentation` → `layout` (`0` reverb, `1` drums, `2` sub, `3` sub+drums, `4` reverb+drums); `melo_tone`/`sub_tone` candidate index → tone id `[11,8,2,10,6,4][index]` (conversion only — the editors list every tone in the library).
- `chords` → `chords`: `description` → `name`, `progression` → `entries`, add `id` and `bars: 8`; entries keep `loc` plus exactly one of `notes`/`repeat`.
- `base` → `bass`: strings → `[Option<u8>;16]` (`.` → null hold, `0` → rest, digit → degree); add `name` (`Bass 1`…).
- `drums` → `drums`: strings → `[Option<u8>;16]` (`0` → null hold, digit → instrument key); there is no rest cell; add `name` (`Drums 1`…).
- `rhythm.json` → `rhythms`: the 63 raw arrays → 16 three-way cells (`0` onset, `null` hold, `-1` rest; truncate or pad to 16, dropping the 17-cell array's trailing `null`), add `id` and `name` (`Rhythm 1`…).
- `tones.json` and `patterns.json` keep their fields; add `id` (source order); instrument `key` is the hex part of `":1"`.

**Transpose and Keep notes.** The overlay carries `transpose` (−5..=6) and `keep notes` (default on). A transpose change commits when the field is confirmed. With `keep notes` on, the commit performs a notes-only shift in place — never a regeneration — of the target: the selected pool pattern when the overlay targets Generate pattern, or the open song's arrangement patterns when it targets Generate song. The whole change is refused with an error, keeping the previous `transpose`, if any pitch would leave `0..59`; on success the new value is written to `generator.transpose` and to each shifted pattern's `origin.params.transpose`. A Generate or Regenerate that follows applies the stored `transpose` once to freshly generated notes. With it off, `transpose` is only a generation parameter, stored in `origin.params` and used when the pattern is (re)generated.

### Compilation, playback, export

**Compile.** Convert the arrangement to a row timeline: for each slot, for each of 16 steps, build a row `[speed, beat, tick, (tone, volume, gate, note) × 4]` using the Python row semantics; `tick = 48 / step_den`, and `beat` is carried for display only. Song defaults apply first; step overrides persist forward across the whole timeline; a pattern's step 0 control values reapply when the pattern is entered; when a pattern's effective layout differs from the previous pattern's, the four channel states are reset to the initial state (tone 0, volume 7, gate 16, quantize 1.0, note rest) before applying the step-0 controls, so lane remapping cannot carry tone/volume/note state between lanes; when the layout is unchanged, the lane state is never reset at a pattern boundary — it is one cumulative array over the flattened timeline, exactly as `sounds.compile` carries `states` across all rows. Inactive lanes get `Rest` (`-1`) notes, not `None` notes, so a lane that becomes inactive cannot keep sounding; they still carry controls. The tracker's dimmed inherited-value display applies the same layout-change reset, so the UI cannot show inherited controls the compiler has already reset. `beat = num * 48 / den` (the source's `list_beat`), giving 6..60 for the nine allowed meters; it is carried for display and bar lines only. The compiler's note length uses `speed * (48 / step_den)`; meter/beat is display-only and does not change note length, matching `sounds.py`, which reads only `item[0]` and `item[2]` for timing.

Port `sounds.py` `compile` and `putNotes` exactly, except the layout-change state reset above (a deliberate divergence); the parity fixture's two slots share one layout, so its bytes still match Python. Output: four channels, each `[notes, tone, volume, effect, speed]` where speed is `1`. Channel state starts at tone 0, volume 7, quantize 1.0, note rest; that is the state slot 0 starts from, and only slot 0 or a pool preview begins there. The `notes` string is a **token stream** — one token per tick, each `r` or `<name><octave>` (1–3 chars) — while `tone`, `volume` and `effect` are one character per tick. Apply the source's `shorten` to `tone`, `volume` and `effect` only, after building them: a field whose characters are all identical collapses to its first character, and a shortened field is expanded by modulo when a play range slices it. `notes` is never shortened — it stays one token per tick at full length, so an all-rest lane keeps its `r` per tick rather than collapsing to a single `r` (collapsing it would end channel 0 early and stall the playhead); a play range slices `notes` by token count, not by modulo characters. `putNotes` is called for all four channels on every row, so an unused lane yields a full rest string; a channel is `null` only for an empty row list, which a non-empty arrangement never produces. Record `step_tick_offsets` and `slot_tick_offsets` in compiled ticks (one tick = 1/120 s), accumulated exactly as `putNotes` does: each row advances a 1/48-unit carry by `note_len = speed * (48 / step_den)` and emits `floor((carry + note_len) / 48) - floor(carry / 48)` ticks. At a constant step that is `speed / step_den` ticks per step, so one 1/16 bar is `speed` ticks. Never use `speed * bar` or character offsets. `music.json` is the JSON array of the four channels.

**Playback.** Initialize pyxel once in `main`: `pyxel::init(1, 1, None, None, None, None, None, None, Some(true))`, wrapped in `std::panic::catch_unwind`. If init returns `Err` or panics, run in silent mode: playback uses a wall-clock timer, `music.json` export still works, and the status shows `audio unavailable`.

The audio trait is the seam every audio caller uses: `preview_note(note: u8, tone: ToneId)`, `preview_instrument(note: u8, instrument: InstrumentId, tone: ToneId)` (the instrument overrides the note, as the source's `pattern` argument does, while `tone` supplies attack, release and vibrato — the source's `piano_tone`), `play(compiled: &CompiledSong, start_slot: usize, end_slot: usize, slice_start_tick: usize, seek_tick: usize, looped: bool)` (`slice_start_tick` is the tick where the slice begins; `seek_tick` is the cursor/seek offset inside that slice; slot-range play passes `0, 0`, while the tracker sets `slice_start_tick` to the `<<` row's tick offset or 0 and `seek_tick` to the cursor step's offset relative to the slice start), `stop()`, `stop_preview()`, and `position() -> Option<StepPosition>`. The pyxel implementation is wrapped by the poison-safe locking below; the silent implementation makes preview/play/stop/stop-preview no-ops and reports position from `Instant`.

`RcSound` and `RcChannel` are `Arc<Mutex<...>>`. Lock with `unwrap_or_else(std::sync::PoisonError::into_inner)`; never `unwrap` runtime audio state.

On play: compile the song; for each channel create `Sound::new()`, lock it, and call `set(notes, tone, volume, effect, 1)`. `Sound::set` and `Channel::play` return `Result` in the pinned pyxel-core and neither result is unwrapped: a failure sets the status to an audio error and disables playback and audition, while editing and export keep working exactly as with `audio unavailable`. Pass the four `RcSound`s directly to `pyxel::channels()[ch].play(vec![sound], seek_tick as f64 / 120.0, loop, false)`; do not use the global sound bank.

Play range / start slot: find the start and end ticks from `slot_tick_offsets` for the range, then add `slice_start_tick` to the slice start. `seek_tick` is a seek inside the slice, used at play time and not applied to the slice. For `tone`/`volume`/`effect`, slice characters from the slice start; for `notes`, count tokens to the slice start and take the resulting token count, preserving multi-character tokens. When the requested span runs past the file, apply the source's modulo repeat to whichever channel is short. Create fresh `Sound`s from the slices, then play them looped. Stop: lock each `RcChannel` and call `stop()` for all four.

Playhead: `Channel::play_position()` returns elapsed seconds for channel 0. Convert to a **tick** index with `floor(elapsed_seconds * 120.0)` (compiled speed is 1, 120 ticks/second), add `slice_start_tick + seek_tick`, then binary-search the step offsets. In silent mode use `Instant` elapsed with the same conversion. The event loop ticks every ~16 ms and redraws while playing.

The playback module publishes exactly one **current step view** — step index, slot index, and, per active lane, the resolved tone plus that lane's state at the step: `Pitch(u8)`, `Rest`, `Hold` (no new note), or `Drum(u8)`. The distinction between `Rest` and `Hold` is required: the strip clears a marker on `Rest` and keeps the previous one on `Hold`. The view has already applied inherited lane controls; the piano strip consumes it and nothing else recomputes playhead maths.

**Export.** The Export page writes `export/music.json` only; create `export/` if missing. Write atomically. Errors keep the previous file and show status. Export requires at least one arrangement slot and one pattern; otherwise show an error.

### UI — shell

Five mode tabs: `Songs`, `Configs`, `Song`, `Library`, `Export` (switched with `[`/`]`). Library sub-tab row: `Presets`, `Chords`, `Bass`, `Drums`, `Rhythms`, `Tones`, `Instruments`.

Vertical split, top to bottom: status line, tab row, content, piano-strip bar row, piano-strip sharp-key row, piano-strip white-key row, key hints (1 row).

The status line shows app name, the open document's filename (always the filename, never the title), dirty marker, BPM/slot/step and audio state. No `MIDI` state — there is none. A transient message occupies the status line's tail — `Copied`, `Pasted`, `Undone`, `Cannot undo`, `Redone`, `Cannot redo`, `No copied data`, `Cannot paste`, `Pasted past the bar` (paste overflow), `Saved`, `Loaded`, `Exported` — and clears on the next edit or after two seconds; refusals are always shown, never silent.

No left navigation sidebar. Text fields use a single-line editor: Char/Backspace/Delete/Left/Right/Home/End edit; Enter commits; Esc cancels. Each render pass records clickable rectangles with their action; a mouse click resolves the topmost rectangle, and the wheel scrolls the focused list/grid. Keyboard is always sufficient.

Tracker, generator and help are **content-area overlays**, not full-screen: they fill the content area and exclude the status line, tab row, strip rows and hint row, so the strip stays visible. This supersedes the plan's "Full-screen; `Esc` returns to Song". Dialogs (confirmations, error dialogs, template apply) also render inside the content area; while one is open it captures all input, so clicks in the strip's area do nothing but the strip remains visible. Dialog keys: `←`/`→` or `Tab` select, `Enter` confirms, `Esc` cancels (the non-destructive option), and initial focus is the non-destructive option (Cancel/No). A click on the single cell where a sharp overlaps two white keys resolves to the sharp.

Minimum supported window 100×30. At that size nothing is dropped: status + tabs + three strip rows + hints = 6 rows of chrome, leaving 24 content rows. The degradation ladder applies only below 30 rows, at these exact heights: at 30+ rows nothing is dropped; below 30 rows drop the key-hint row; below 29 rows drop the drum abbreviations (the bar row remains for the range bars); below 28 rows drop the bar row (the two key rows remain). The sharp-key and white-key rows are never dropped, so the floor is content + two key rows; content shrinks below that floor to whatever is left. Width never degrades: the 74-cell strip fits 100 columns.

### UI — piano strip

The widget is a **keyboard strip**, not a note-block piano roll: the tracker grid already is the time view. It is owned by the shell, not by any screen, and is present on all five tabs, the tracker overlay, the generator overlay and the `?` help overlay. The screens requiring it are an explicit registry enumerated by the shell: a `Screen` enum plus a table mapping each variant to its title and render function, which both the render dispatch and the shell test iterate.

**Layout.** Three rows at the supported minimum and above: bar row, sharp-key row, white-key row. Width: 35 white keys at 2 cells each = 70 cells, plus `<<` and `>>` outside the key band = 74 cells, which fits every supported width. The five-octave keyboard is always fully drawn; there is no horizontal clipping. Labels sit inside the key band so the `<<`/`>>` cells never overwrite a key. The drum abbreviations stay on the bar row at every width; above 160 columns the bar row has room for all of them, and below that the ones that do not fit are clipped from the right, which is why the minimum-size ladder drops them before it drops the bars. White `C` keys additionally carry their octave number when there are at least 160 columns, which is purely decorative and does not change at the 100×30 floor. The song name is right-aligned on the sharp-key row beyond the last key, truncated with `…` to the free width and hidden when fewer than 8 cells remain; it is `metadata.title` when non-empty, else the filename (the status line always shows the filename).

**Keyboard.** A fixed graphic for notes 0..59: five octaves, white keys 2 cells with note letters, sharps 1 cell overlapping the white-key boundary. Same note-to-key layout as the generator's five-octave graphic (`get_piano_xy`), re-scaled from 6-cell to 2-cell white keys.

**Input octave and band.** An index `o` in `0..=4`, default `2`, persisted in `.bgmrat-settings`. It does not scroll or relabel the keyboard; the five-octave graphic stays fixed. Note entry uses one octave of keys — `C F V G B N J M K , L .` cover pitch classes 0..11 — so a key press writes `note = o*12 + pitch_class`, kept only while the resulting note is `0..=59`. The strip draws the resulting **input band**: `12*o ..= 12*o + 11`, always 12 notes. Concretely, at `o=0` the band is `0..=11` and at `o=4` it is `48..=59`, never outside 0..59. The band is exactly the writable set, so it never highlights a key the keys cannot write. `<<`/`>>` and `Alt`+`Left`/`Right` both change `o`, clamped to `0..=4`, with the arrows dimmed at the ends.

**Playback markers.** One marker per active pitched lane (melody, bass, and sub or reverb when the effective layout enables them); drums get no pitch marker because it has no pitch. The source draws markers only for melody, bass and sub, so the reverb marker is an extension. A marker shows the lane's note for the current step. A step holding no note keeps the previous marker; a rest clears it. Stopping stops drawing but does not clear the recorded markers, so resuming mid-song redraws the marker from before the stop; markers are cleared on new/open, generate/regenerate, transpose or rebuild accompaniment (the source's `saved_playkey` clears on init, load and transpose; clearing on generate/regenerate/rebuild is an explicit extension so stale markers never outlive the notes they described).

**Note-range bars.** The melody bar is derived from the open song's generator settings: `generator.melo_lowest_note ..= generator.melo_lowest_note + 16`. With no song open it comes from the first preset of the compiled-in built-in library (that preset's `melo_lowest_note = 28`); an empty preset library means the melody bar is not drawn. The bass bar is not song-dependent: it is always `BASE_HIGHEST_NOTE - 23 ..= BASE_HIGHEST_NOTE`, where `BASE_HIGHEST_NOTE = 26` is the ported constant and there is no library or song field for it. Bars are clipped to 0..59 and never expand or scroll the keyboard. The source's third bar for the sub-melody (`bhn-20 ..= mln+13`) is deliberately omitted.

**Drum abbreviations.** One abbreviation per instrument in the open song's library (the compiled-in built-in library when no song is open), in key order, labelled `<abbr><key>` (e.g. `BD1`, `BDA`), on the bar row. The instrument whose `key` matches the hex digit in the current step's drums-lane note string (`":1"`..`":9"`, `":a"`..`":f"`) is highlighted — compare the parsed key, not the string, since the port stores it as `u8`. The drums lane's `tone` is unrelated and is never compared. Display-only; not clickable.

**Cursor echo (tracker only).** While the tracker overlay is open and the cursor sits on a pitched lane cell, the strip marks that cell's note in the cursor-lane colour, distinct from playback markers. A cursor on the drums lane or an empty cell draws no echo. Where an echo and a playback marker land on the same key, the echo is drawn last (cursor wins).

**Interaction.** Click a white or sharp key → audition that note. Click `<<`/`>>` → input octave ±1. `Alt`+`Left`/`Right` → input octave ±1; this is a shell keymap entry and the tracker no longer owns it, and it never moves the tracker cursor or lane and is ignored while playing or in a range selection. Both routes call one `shift_octave(delta)` operation clamped to `0..=4`.

Audition is **refused during any active playback** — the song transport and the tracker's own pattern play/loop alike. The four pyxel channels belong to playback and no channel is reserved for preview, so a preview during playback could hijack one.

Audition tone, in precedence order: the selected tone on the Library Tones page; the selected instrument on the Library Instruments page (passed as the preview's `pattern`, as the source does, since an instrument overrides the clicked note); the tracker's current cursor lane tone when the tracker is open; then the selected pool pattern's step-0 melody tone when that pattern has one; otherwise tone id 0 when the library contains it, else the first tone id of the open song's library (or the built-in library with no song). The tone passed with an instrument preview is the same fallback (tone id 0 when present, else the first tone id). With no tones at all, both tone and instrument audition are silent no-ops, because an instrument still needs a tone for attack, release and vibrato.

Audition sound is built with the source preview's state: note count 1, volume 7, quantize 0.5, duration 0, tick 0, note length `960*48` — one note, no gate. The clicked key stays highlighted while the mouse button is held, and release cuts the preview through `stop_preview()` (source behaviour). It never marks the song dirty, never writes steps, never moves the tracker cursor and never selects a lane.

The strip does not suppress input during tone editing, and each changed ADSR field re-auditions the tone; both are extensions over the source, which has no ADSR audition. During a range selection the arrow keys belong to the selection, so octave shifting is suppressed; key clicks still audition because audition writes nothing, which is also an extension — neither source app has mouse audition. Audition outside the tracker is mouse-only — the one documented exception to keyboard sufficiency.

**Data dependencies.** Read-only: the open song's tone list, instrument list and preset library (the compiled-in library when no song is open); the open song's `generator.melo_lowest_note` and effective layout; the current step view. The strip never recomputes playhead maths, never reads compile output and never triggers a recompile.

**Persistence.** `.bgmrat-settings` is a small versioned JSON file holding `version` and `piano_octave`, written atomically on change. Read at startup; a missing file, unreadable file, wrong version, malformed JSON or out-of-range octave all fall back to the default silently. Settings never produce an error dialog, never block startup, and are never part of any library scan.

**Tracker delegation.** The tracker overlay no longer draws a piano; the shell strip is the only one on screen. The tracker keeps one-octave note entry into the cursor cell (`C F V G B N J M K , L .`, auditioned through the audio seam, then the cursor advances one row), `1`-`9` and `A`-`F` drum entry on the drums column when the instrument key exists, `R`/`-` rest, `Space` hold-and-down, `Backspace` clear-lane-and-up, its own playhead and row highlight, and supplies the cursor state for the echo. Its `Alt`+`Left`/`Right` handler is deleted in favour of the shell entry.

### UI — Songs

Table of `<name>.bgmrat` in cwd. Columns: name, BPM, bars, patterns, modified. The name column shows `metadata.title` when non-empty, else the filename. Actions: New, Open, Save, Save As, Rename, Delete, Refresh. New starts from the compiled-in built-in libraries. Unsaved prompt before Open/New/quit.

A new song's generator block is preset 0's values, matching the source's `set_preset(0)`: `preset: 0`, `speed: 216`, `chord: 0`, `bass: 4`, `bass_quantize: 14`, `drums: 4`, `melo_tone: 11`, `sub_tone: 11` (candidate index 0 converted), `melo_lowest_note: 28`, `melo_density: 2`, `melo_use16: true`, layout `{sub: true, drums: true, reverb: false}` (instrumentation 3), `transpose: 0`, `bars: 8`, `share_identical: true`, meter 4/4, step 1/16. The seed is drawn from the OS RNG when a new song is created and stored in `generator.seed`, so the first Generate is deterministic for that seed and can be reproduced; `Ctrl+N` starts an empty pool and arrangement with `playback { loop: true, play_start: 0, play_end: 0 }`; Generate fills the pool and then sets `play_start = 0`, `play_end = arrangement.len() - 1`, so the first generated song plays in full.

### UI — Configs

Table of `<name>.bgmrat-config` templates in cwd. Columns: name, library counts, modified. Actions: New (built-ins), Save from song, Apply to song, Rename, Delete, Refresh. Templates are snapshots: written from the open song, applied to it on demand. Nothing in the tab is opened as a document or edited in place, and deleting one is a plain file delete with a confirmation.

### UI — Song

Split panes: pattern pool left, arrangement right; `Tab` switches focus. Pool columns: label, name, use count, effective layout, origin. Arrangement: vertical table with columns slot index, label, pattern name, use count, effective layout; playhead row; play-range markers; loop.

Pattern creation: New empty (16 empty steps, `layout: null`, `chord_spans: []`, no origin), Generate (opens the generator overlay targeting a new pattern), Copy independent (new id, name + " copy", all fields duplicated), Delete (removes the pattern and every arrangement slot that references it; when referenced it confirms first and names the use count and affected slots; deleting the last referenced slot clamps the play range to `0/0` when the arrangement becomes empty). Arrangement editing: insert reference, duplicate reference, remove, move up/down. `Enter` on a pool pattern or arrangement slot opens the tracker overlay for that pattern. The page also carries song metadata, BPM/meter/step defaults (the BPM default is a cycle over the source's valid raw speeds `{360,312,276,240,216,192,168,156}`), transport, play range, current slot/step. `G` opens the generator overlay; `E` opens the Export page.

Transport and play range: `Space` plays/stops the song from `play_start` to `play_end` (the schema has no unset range: for a non-empty arrangement the whole arrangement is the explicit range `play_start = 0`, `play_end = len - 1`); the playhead row is the arrangement row being heard and the arrangement cursor follows it while playing. `L` toggles `playback.loop`. The arrangement pane draws a play-range strip above its rows with an `S` and `E` handle, draggable with the mouse (a drag clamps each handle against the other, and a changed range while playing restarts playback from the new start). Keyboard: `Ctrl+Home` sets `play_start` to the cursor slot, `Ctrl+End` sets `play_end` to the cursor slot, each clamped so `start <= end`; `Ctrl+Shift+Backspace` resets the range to the whole arrangement (`play_start = 0`, `play_end = len.saturating_sub(1)`; an empty arrangement is `0/0`). Removing or moving arrangement slots clamps both handles into `0..=len-1` when non-empty so `start <= end` holds, and an empty arrangement stores `play_start = play_end = 0`. Setting or moving a range never moves the arrangement cursor, and the transport plays `play_start..=play_end` looped per `playback.loop`.

### UI — Tracker overlay

Fills the content area; `Esc` returns to Song. Header: pattern label/name, chord (the first span's label, plus `+n` when the bar holds more), effective layout, use count, anchor slot, song defaults. 16 step rows and four channel columns: melody, bass, then the active optional lanes in the fixed order `sub`, `drums`, `reverb`, then inactive lanes in that same order while columns remain, dimmed and editable but not played; the one lane without a column is reached by changing the pattern's layout override. The grid is always 16 steps per bar; the source derives rows per bar from meter/step, so a fixed grid is a deliberate divergence, and bar lines are always every 16 steps. The cursor is a (control column | lane) × step position. The step list is exactly 16; a seventeenth, non-editable pad row sits below step 15 for source muscle memory, and vertical movement wraps over the 17 display rows. Note and drum entry at step 15 writes there and does not advance or extend; `Space` at step 15 does not move; the pad row accepts no writes and `Backspace` on it only moves up. The wheel moves the cursor row and clamps. Lane headers name the lane, so a `{drums,reverb}` pattern shows drums and reverb in channels 2 and 3. Left `BPM / Beat / Tick` override block; per-lane `Tone / Volume / Gate / Note`; inherited control values dim, explicit changes bright. Tone editor overlay (`Tab`), parameter popups (`;`/`@`), range selection (`Shift`), playhead. Inactive lanes stay dimmed and editable, preserving the four-lane tracker look.

Editing: one-octave note entry on `C F V G B N J M K , L .`; a note key auditions and advances the cursor one row. Entry is scoped by the cursor's lane: on the drums column, `1`–`9` and `A`–`F` audition and write `":n"` (hex, case-insensitive) only when an instrument with that `key` exists, and a key with no instrument is a silent no-op with no advance; on a pitched column the drum keys do nothing. Restricting drum entry to the drums column is a deliberate divergence: the source lets any channel carry a drum marker. Note, drum and rest entry is ignored while playing and while a range selection is active, but `Space`, `Backspace`, arrows and `Tab` still work while playing. With the cursor in the left BPM/Beat/Tick block, a note or drum key auditions but does not write and does not advance, and `R`/`-` does nothing. In that block `Space` only moves down, and `Backspace` clears the row's BPM/Beat/Tick override (never row 0) and moves up.

`Space` sets the lane's note field to hold — a sustain, not a rest — and moves down. `Backspace` clears tone, volume, gate and note for the lane, moves up, refuses the first control cell `(0,0)`, and in a range selection deletes the whole block without moving, except that step 0's BPM/Beat/Tick cells are always preserved (the source's range delete skips `row == 0 and col <= 2`). `R`/`-` writes `-1` and advances one row.

`Shift` toggles range mode. Crossterm does not deliver a bare `Shift` in most terminals, so `F8` is the fallback and both keys do the same thing. The anchor is the cursor where range mode was entered; entering it in the control column selects the whole row; copy, play-start and `Backspace` exit it (the source keeps the selection after a range delete; a deliberate divergence). With no range active, the range degenerates to the cursor row and its lane block, so copy, paste and transpose still act on a single cell block. `Ctrl+C` copies whole channel blocks over the inclusive range (the three timing columns included when the range starts at column 0) and stores hold cells verbatim. `Ctrl+V` paste refuses with no buffer, refuses into the control column unless the buffer is full width, refuses the whole paste when the buffer would extend past step 15 (it never truncates or grows the pattern), skips hold cells into row 0's timing columns, and advances the cursor by the buffer height. `O`/`I` transpose ±1 semitone with key repeat (matching `pyxel-tracker`; `Ctrl+O`/`Ctrl+I` are aliases), skips the control column, touches only pitches and clamps each pitch to `0..=59` (the source's `util.range`), and pushes no undo snapshot. Compile resolves `":n"` through the instrument list on every channel, so a drum key stored in any lane plays as that drum; the drums lane is only the tracker's writing convention. No MIDI input.

Tone editor (`Tab`, closed by `Tab` or `Esc`): seven rows — name, wave, attack, decay, sustain, release, vibrato. Opening selects the cursor lane's effective tone. `↑`/`↓` move between rows; on the name row `←`/`→` select which library tone is edited and auditioned, and the inline name editor accepts `a-z`, `0-9`, space, `-` and `_`, with `Backspace` deleting the last character (max 15); on the other rows `←`/`→` adjust the field, digits accumulate a value (attack/decay/release/vibrato 0..=240, sustain 0..=100), and `Backspace` zeroes the field on the numeric rows, while on the wave row it selects `"P"` (the source writes an unusable `0`). Edits write the tone live with no confirm. Re-auditioning after an ADSR change is an extension over the source, which stays silent.

Parameter popups (`;` and `@` are aliases): in the control column, rows BPM, Beat, Tick and Layout: BPM (±8 raw tempo, clamped 120..=432; a step override only, it never writes the song default), Beat (cycles the nine meters; editable only on a row that starts a bar, refused elsewhere as in the source), Tick (cycles 1/4, 1/6, 1/8, 1/12, 1/16, 1/24, 1/48), and Layout (`←`/`→` cycles the six valid layouts; the row edits the **pattern's** `layout` override, not the song default, and `Backspace` clears it to `layout: null`); in a lane, Instrument (any tone id in the song's library; the source's 0–15 clamp is not ported), Volume (1..=7), Quantize (1..=16). The initial row remains 2 (Tick) in the control column and 1 in a lane; `↑`/`↓` moves between rows, and the popup snapshot push/pop rule is unchanged. Editing an inherited (dimmed) field starts from the effective value and writes an explicit override; the source instead starts from its own first/minimum baseline — the first list entry for Beat/Tick, the minimum for a lane, and the clamped 120 for BPM (a deliberate divergence). Values apply immediately; `Enter`, `;`, `@` and `Esc` close without cancelling, `Tab` closes into the tone editor, `Backspace` clears the field, digits accumulate, and every other key is swallowed. Clearing a row-0 timing field (BPM/Beat/Tick) is refused — `set_item` ignores it — so the song can never lose its initial tempo or meter. A snapshot is pushed when the popup opens and popped again if nothing changed.

Transport: `Enter` compiles and plays the open pattern from the cursor step. The slot anchor is the arrangement slot that opened the tracker (shown in the header); the pool has no slot, so an unreferenced pattern is played as a temporary one-slot arrangement. The tracker has no slot range of its own. Playback loops from the `<<` start row when one is set, otherwise from row 0. `Ctrl+Enter` toggles the start row at the cursor; the marker is drawn as `<<` in a two-cell gutter left of the control column. `Enter` again stops and snaps the cursor to the last played row. The audio seam takes the slice start and seek separately: the tracker compiles the open pattern as a one-slot arrangement, sets `slice_start_tick` to the `<<` row's tick offset (or 0), and sets `seek_tick` to the cursor step's offset relative to the slice start, so the loop restarts at the slice start (`<<`); a slot-range play passes `0, 0`. When the cursor is above the `<<` row, the range starts at the cursor and the loop restarts there (a deliberate divergence from the source, which loops forward to `<<`). While playing, undo/redo, copy/paste, transpose and note/drum/rest entry are ignored.

Pattern actions: rename, copy to new pattern, regenerate (`Ctrl+R` new seed, `Ctrl+Shift+R` same seed), rebuild accompaniment (`Ctrl+B`, keep melody), layout override, clear, play/stop. Edits apply to the definition; all arrangement references update. Undo stack: song snapshots, cap 100 (deliberate divergence from the source's 30); push before each mutating edit and clear redo on push; a tone edit pushes one snapshot per tone-editor session, coalesced, not one per keystroke; copy, transpose and selection changes push nothing; the stack is cleared on new/open (a deliberate divergence from the source, which keeps it); restore clamps the tracker cursor but does not restore the lane or range selection.

### UI — Generator overlay

Opened from Song with `G`; `Esc` cancels. Fields: preset, seed (random/edit), bars, share identical, transpose, keep notes, chord progression (for Generate song), pattern chord progression + entry (for Generate pattern; default entry 0), tempo (a cycle over the source's valid raw speeds `{360,312,276,240,216,192,168,156}`), meter, step note, bass, bass quantize, drums, melody tone, sub tone, lowest note, density, use 16ths, default layout. Selecting a preset copies its parameters into the form without generating; generation still requires an explicit Generate action. Actions: Generate song (confirm if the pool is non-empty; replaces pool + arrangement and resets the play range to the whole arrangement; undoable) writes the entire overlay form to `generator`: `preset` (the selected preset id, or `null` if edited manually), `seed`, `bars`, `share_identical`, `speed`, `meter`, `step`, `chord`, `bass`, `bass_quantize`, `drums`, `melo_tone`, `sub_tone`, `melo_lowest_note`, `melo_density`, `melo_use16`, `transpose`, `layout`; Generate pattern (adds one pattern and a reference, using the selected pattern chord entry) writes only the new pattern and its `origin`, not the song's generator defaults; and Rebuild accompaniment (keeps the target pattern's melody). Selecting a preset still only fills the form without generating. Returns to Song with the result selected; shows pattern count, shared slots (arrangement slots minus the number of distinct pattern definitions they use), bars and seed.

### UI — Library

Split layout: item list left, editor right, actions bottom. Sub-tabs:

- **Presets**: name + the preset fields + layout; Apply sets the generator form.
- **Chords**: name, bars, entry table. Each entry: `loc` plus a 12-cell pitch-class strip or a repeat selector. In the strip, click cycles a cell empty → tone → required, a separate root marker sets `base`, and the derived chord label and roman numeral show read-only beside it; the mask is never typed as text. Validate at least one entry, sorted/unique locs, 12 cells present, valid roles, at least one `1` or `3` cell, a `base` cell that is `Required`, `Root` or `Tone`, and a `repeat` whose span and source span are both whole bars (`loc % 16 == 0`, length a multiple of 16) and whose span length equals its source span's. Invalid edits block Save and the error names the offending cell.
- **Bass**: name, basic/final 16-step rows. Cells `1`-`4` = degree, `·` = hold, `0` = rest; `Ctrl+C` copies basic to final. The degree legend above the rows reads `1` = fifth, `2` = root+octave, `3` = fifth+octave, `4` = root+2 octaves, relative to the bar's chord root.
- **Drums**: name, basic/final 16-step rows. Cells `1`-`9`/`A`-`F` = hit, `·` = hold (stored as `null`); no rest cell. The instrument legend above the rows lists `<abbr><key>` for every instrument that exists, in key order — keys are 1..=15 shown as uppercase hex, the built-ins use 1, 2, 3, 5, 6, 7 and leave 4, 8, 9 and `a`–`f` free, so keys are never assumed contiguous, a key with no instrument is a dead key dimmed in the hint, and a cell shows the hex digit, which is exactly the key to press. The chip matching the cursor cell's digit is highlighted. The rows are labelled `basic` / `final` with the generation rule as a read-only hint (`bars 1-3 of 4` / `bar 4`, from `bar % 4 < 3`). The editor is lossless for this item type: a drum pattern has no fields beyond `name` and the two rows, and every cell is hit or hold.
- **Rhythms**: name, 16-step grid; cells `0` = onset, `·` = hold, `-` = rest; `P` previews the row (below).
- **Tones**: name, wave, ADSR, vibrato; ADSR graph; audition.
- **Instruments**: key, abbr, name, wave, note sweep, decay, sustain, velocity; audition. The item list row shows `<key> <abbr> <name>`. The note sweep must keep at least one pitch — clearing it is refused with an inline error, since compilation indexes an empty sweep.

**Presets editing.** The editor pane shows the name plus the preset's generator fields (`speed`, `chord`, `bass`, `bass_quantize`, `drums`, `melo_tone`, `sub_tone`, `melo_lowest_note`, `melo_density`, `melo_use16`, `layout`), each cycling only values that exist in the open song's library and in the source lists, so a preset can always be applied. The name row is the single-line name editor; other rows take the generator overlay's widget kinds (`←`/`→` cycles, digits accumulate or open the numeric edit). `Apply` copies the preset's fields into the generator overlay form and touches nothing else: it never generates, never mutates the song, never marks it dirty and pushes no undo, and the form-only fields (`seed`, `bars`, `meter`, `step`, `transpose`, `keep_notes`) stay as they are. `Add` appends a preset initialized from the current generator form, named `Preset <n>` with the smallest unused positive `n`, so a new library entry starts from a real setting; `Copy` duplicates the item as `<name> copy` under a new id; every commit pushes one song snapshot.

**Chords entry editing.** The entry table is a list (arrows, click) with columns `bar.step` (derived from `loc`), kind, and a summary of the mask or the repeat target. `Ins` adds an entry at the next free bar boundary at or after the cursor's bar and always inserts in sorted position, so it never creates a duplicate `loc`; if no free boundary exists below `bars * 16` the action is refused with an inline message. `Del` removes the selected entry and is refused when it is the only entry or the target of another repeat, with an inline message. `Enter` on the loc cell opens an inline numeric edit of the step value and re-sorts on commit; a value outside `0..bars * 16`, a duplicate, or a value that would leave a span empty blocks the edit and keeps the previous value. `Enter` on the kind cell toggles `notes` ↔ `repeat`, and `←`/`→` chooses which earlier entry it repeats; a repeat with no earlier entry is refused. In the pitch-class strip, `←`/`→` move the focused cell, `Space` cycles empty → tone → required, digits `0`/`1`/`3`/`9` set the role directly, `2` sets the root, `Backspace` clears, and `R` sets the root marker on the focused cell; the bullet above owns the mouse behaviour. The derived label is read-only. Two entries may carry the same mask — only `loc` must be unique — and every edit stays in memory until the song Save flow writes the song. `Add` appends `{name: "Progression <n>", bars: 8, entries: [{loc: 0, notes: <the compiled-in built-in progression 0 entry 0 mask>}]}` with the smallest unused positive `n`, so a new progression is valid on creation (one entry, root and required tones present); `Copy` duplicates the item as `<name> copy` under a new id with the same bars and entries.

**Drums editing.** Focus in the right pane is name → step grid → actions (`Tab`/`Shift+Tab`, wrapping). The grid cursor is a (row, step) pair: `↑`/`↓` switches basic ↔ final, `←`/`→` moves the step, both wrapping, `Home`/`End` jump to step 0/15. A hex key `1`-`9` or `A`-`F` (case-insensitive) writes that key and advances one step (stopping at step 15, never wrapping into the other row); it auditions the instrument through the audio seam when no playback is running, and a key with no matching instrument is a silent no-op with no advance, so keyboard entry can never store an invalid cell. `0` or `Space` writes a hold and advances, `Backspace` writes a hold and steps back, `Enter` auditions the cursor cell (no-op on a hold), `Ctrl+C` copies basic over final as one undo step, and `R`/`-` do nothing because there is no rest cell — a hit is the only non-hold value. Clicking a cell places the cursor and cycles it hold → each existing instrument key ascending → hold, mirroring the Chords strip; right-click writes a hold.

**Drums preview.** `P` (or the editor's `Preview` button) loops the cursor's row: the editor builds a temporary one-bar pattern whose melody, bass, sub and reverb lanes are all holds, fills the drums lane from that row, gives it drums tone id 15 when present else the first tone id (the same fallback generation uses), and compiles it with the open song's speed, meter and step through the same transport as the tracker — so the preview is what generation would produce for that row. It replaces any running song playback (one transport), loops until `P` again, and stops on a row or item change, a sub-tab or tab change, and `Esc`; a cell write while previewing is picked up at the next loop boundary, so the bar being heard is never cut off; it never mutates the song, never marks it dirty and pushes no undo. The previewed row shows a step playhead over its 16 cells, which keeps running silently when audio is unavailable. Key entry still writes during preview, with the audition skipped because audition is refused whenever playback runs.

Grid cells hold hex digits only, so a pattern cannot be typed into an invalid state; the one dangling-digit path is an instrument whose `key` changed, so editing an instrument's `key` is refused, naming the referencing drum patterns and song pattern lanes, while the old key is still referenced. `Add` appends `{name: "Drums <n>", basic: [null; 16], final: [null; 16]}` with the smallest unused positive `n`, `Copy` duplicates the item as `<name> copy` under a new id, `Rename` focuses the name field, and every cell write, row copy, Add, Copy, Delete and Rename commit pushes one song snapshot.

**Bass editing.** Focus and cursor rules match Drums editing: name → grid → actions, arrows wrap across the 16 steps and between the two rows, `Home`/`End` jump to step 0/15. `1`-`4` writes that degree and advances (stopping at step 15), `0` writes a rest and advances, `Space` writes a hold and advances, `Backspace` writes a hold and steps back, `Ctrl+C` copies basic over final as one undo step, and `R`/`-` do nothing. Clicking a cell places the cursor and cycles it hold → degree 1..4 → rest → hold; right-click writes a hold. The rows carry the generator's band roles as a read-only hint: `basic` for bars 1-7, `final` from bar 8 (`loc // 16 < 7`). `P` previews the cursor's row on the same temporary one-bar pattern as the Drums preview, with the bass lane filled by the ported bass step for the open song's settings (`generator.chord` progression entry 0, `transpose`, `bass_quantize`), its tone id 7 when present else the first tone, and the other lanes all holds. `Add` appends `{name: "Bass <n>", basic: [null; 16], final: [null; 16]}` with the smallest unused positive `n`; `Copy` duplicates the item as `<name> copy` under a new id; every cell write, row copy, Add, Copy, Delete and Rename commit pushes one song snapshot.

**Rhythms editing.** The grid is one 16-step row, so the cursor is a step (arrows wrap, `Home`/`End` jump to 0/15) and focus runs name → grid → actions. `0` writes an onset and advances (stopping at step 15), `-` or `R` writes a rest and advances, `Space` writes a hold and advances, `Backspace` writes a hold and steps back. Clicking a cell places the cursor and cycles hold → onset → rest → hold; right-click writes a hold. The meanings of `0` and `-` are the source's rhythm encoding and are deliberately not unified with Bass's opposite `0` = rest, because the two data formats differ. `P` (or the editor's `Preview` button) previews the row as one bar of melody: a one-entry rhythm set (this row plus the sentinel terminators) runs the ported note placement for 16 steps with the song's generator settings (chord `generator.chord` entry 0 resolved as Generate pattern does, `transpose`, `melo_lowest_note`), seeded from `generator.seed` so repeated previews of a row are identical, and step-0 melody controls (tone `melo_tone`/volume 6/gate 14), fills only the melody lane, and compiles/loops it like the Drums preview. It is refused with an inline message when the row starts with a hold, because generation never draws such a rhythm, and refused like generation when the library has no tones. `Add` appends `{name: "Rhythm <n>", steps: [null; 16]}` with the smallest unused positive `n`, `Copy` duplicates the item as `<name> copy` under a new id, and every cell write, Add, Copy, Delete and Rename commit pushes one song snapshot.

**Tones editing.** The editor pane is the tracker tone editor's seven rows (name, wave, attack, decay, sustain, release, vibrato) with the same ranges and value rules (L491). `↑`/`↓` move between rows; the name row is the single-line name editor; on the other rows `←`/`→` adjust or cycle the field, digits accumulate (attack/decay/release/vibrato `0..=240`, sustain `0..=100`), and `Backspace` zeroes a numeric row or selects `P` on the wave row. The ADSR graph redraws from the fields and is read-only. `Space` (or the editor's `Preview` button) auditions the tone through `preview_note` at the last note clicked on the strip, defaulting to the song's `generator.melo_lowest_note` (28 from the built-in first preset with no song); a wave or ADSR change re-auditions the same way, refused during playback. `Add` appends `{name: "Tone <n>", wave: "T", attack: 0, decay: 0, sustain: 100, release: 0, vibrato: 0}` with the smallest unused positive `n`, `Copy` duplicates the item as `<name> copy` under a new id, and edits coalesce into one snapshot per editing session like the tracker tone editor.

**Instruments editing.** `Add` on the Instruments sub-tab appends `{key: <smallest unused 1..=15>, abbr: "DR", name: "Drum <n>", wave: "N", notes: [36], decay: 16, sustain: 0, velocity: 100}`, with the smallest unused `n` among existing `Drum <n>` names, and refuses with an inline error when all fifteen keys are taken — the drums lane and the strip address instruments only by their hex key, so a sixteenth instrument would be unreachable. The defaults mirror the most common built-in instrument (`N` wave, one pitch, decay 16, sustain 0, velocity 100). `Copy` duplicates the selected instrument under a new id and the name `<name> copy`, always assigning the smallest unused key rather than the source's, which would collide, and refusing when no key is free. The key field accepts only a value no other instrument holds; the refused-when-still-referenced rule lives in Drums editing.

**Instruments fields.** Focus order is key → abbr → name → wave → note sweep → decay → sustain → velocity → actions (`Tab`/`Shift+Tab`, wrapping). Edits are live with no confirm, matching the tracker tone editor: `←`/`→` adjust or cycle the focused field and typed digits accumulate a value, `Backspace` zeroes a numeric field, and `Space` auditions the instrument through `preview_instrument`, which plays the instrument's own sweep and ignores the note, refused while playback runs. A wave, note or ADSR change re-auditions; key, abbr and name changes stay silent. The preview renders the sweep one pitch per tick, holds the last pitch for the source's 480-tick window, and applies the instrument's wave, decay, sustain and velocity over the fallback tone's attack, release and vibrato, so auditioning sounds exactly like a generated hit. The key row displays uppercase hex; `←`/`→` step to the next free key (wrapping past keys another instrument holds), while typed `1`-`9`/`a`-`f` set a specific key. A typed key held by another instrument, or any change to an instrument still referenced by a drum pattern or song drums lane, keeps the previous value and shows an inline error. Wave cycles `P`/`S`/`T`/`N`. The note sweep is an ordered list shown in tick order and edited in place: `←`/`→` select a pitch, digits set its underlying `0..=59` (shown as a note name), `Ins` inserts a copy after it, `Del` removes it, and removing the last pitch is refused inline. The row scrolls horizontally to keep the selected pitch visible and has no length cap — the sounding window, not the editor, decides how much of the sweep is heard. Decay is `0..=240`, sustain and velocity `0..=100`, and typed values clamp to the bound. `abbr` and `name` use the single-line name editor (story 50). Field edits coalesce into one snapshot per editing session on that item, like the tone editor, not one per keystroke; Add, Copy, Delete and Reset push one snapshot each.

Actions: Add, Copy, Delete, Reorder, Rename, Reset library to built-ins. An empty list shows a single "no items" row while the actions stay live, so `Add` is the way in. Editing requires an open song; with no song, Library pages are read-only and show "open a song to edit its library". Edits change the song's embedded library, are live in memory, are covered by song undo, and are saved with the song. Inline validation errors appear under the edited field; invalid edits block Save.

### UI — Export

Output `export/music.json`. Button: Export music.json. Shows duration, channel count, bar count, pattern count, last export status; duration is the whole arrangement, not the play range. No other export targets. An empty song reports which requirement is missing ("arrangement has no slots" or "pool has no patterns") rather than a generic failure.

### Keymap

- Global: `[`/`]` previous/next mode (wrapping), `Ctrl+S` save the song, `Ctrl+Shift+S` save as, `Ctrl+N` new, `Ctrl+Q` quit, `Ctrl+Z`/`Ctrl+Y` undo/redo (one song-snapshot stack, covering library edits too), `?` help, `Esc` close overlay/back, `Alt`+`Left`/`Right` input octave.
- Lists: arrows, PgUp/PgDn, Home/End, Enter.
- Forms: arrows move, left/right adjust, Enter edit, Esc cancel.
- Dialogs: `←`/`→`/`Tab` select, `Enter` confirm, `Esc` cancel (the non-destructive option).
- Library: `Tab`/`Shift+Tab` cycle sub-tab row → item list → editor fields → actions; `←`/`→` switch sub-tab when that row is focused, and with the list focused `Ins` adds an item, `F2` renames, `Del` deletes and `Ctrl+↑/↓` reorders. `Del` never deletes from a step grid.
- Drums grid: arrows move (wrapping), `1`-`9`/`A`-`F` write the key and advance, `0`/`Space` hold and advance, `Backspace` hold and step back, `Enter` audition, `Ctrl+C` copy basic to final, `P` preview the cursor row (toggle); click cycles a cell, right-click clears it.
- Instruments: `Tab` cycles fields, `←`/`→` adjust or cycle the field, digits accumulate a number, `Backspace` zeroes a numeric field, `Space` auditions, `Ins`/`Del` insert/remove a sweep pitch.
- Bass grid: arrows and `Space`/`Backspace` as the Drums grid, `1`-`4` degree, `0` rest, `Ctrl+C` copy basic to final, `P` preview the cursor row (toggle).
- Rhythms grid: arrows move (wrapping), `0` onset, `-`/`R` rest, `Space` hold and advance, `Backspace` hold and step back, `P` preview the row (toggle); click cycles a cell, right-click holds.
- Chords editor: `Ins` add entry, `Del` delete entry, `Enter` edit loc or toggle kind, `←`/`→` repeat target, `Space` cycle cell role, `0`/`1`/`3`/`9` set role, `2` or `R` root, `Backspace` clear cell.
- Song: `Tab` switch pane, `Enter` edit pattern, `Ins` insert ref, `D` duplicate, `Del` delete the focused pool pattern (confirming when referenced) or remove the focused arrangement slot, `Ctrl+↑/↓` move, `Space` play/stop, `L` loop toggle, `Ctrl+Home`/`Ctrl+End` set play-start/play-end to the cursor slot, `Ctrl+Shift+Backspace` reset play range to the whole arrangement, `G` generator, `E` export.
- Tracker: arrows move (hold repeats at 10/2), `C F V G B N J M K , L .` write c..b of the input octave (auditioning, then advancing one row; `Alt`+`Left`/`Right` shifts the octave), `1`-`9`/`A`-`F` drum entry on the drums column when that instrument key exists, `R`/`-` rest, `Space` hold+down, `Backspace` clear lane cell+up (block delete in range), `Shift` or `F8` range toggle, `Tab` tone editor, `;`/`@` params popup (control-column row Layout included), `Enter` play/stop from cursor, `Ctrl+Enter` start row, `Ctrl+Z/Y` undo/redo, `Ctrl+C` copy, `Ctrl+V` paste, `O` transpose +1, `I` transpose −1 (with key repeat, matching `pyxel-tracker`; `Ctrl+O`/`Ctrl+I` are aliases), `Ctrl+Up`/`Ctrl+Down` previous/next bar start, `Ctrl+R` regenerate new seed, `Ctrl+Shift+R` regenerate same seed, `Ctrl+B` rebuild accompaniment (keep melody).
- Mouse: click tabs/lists/cells/buttons and the strip's keys/arrows; wheel scrolls.

### Implementation order

1. **Scaffold** `Cargo.toml`, `src/main.rs`, terminal setup/restore, event loop skeleton, error type, and the audio trait definition (implemented in step 6). Dependencies: `ratatui = "0.30.2"`, `crossterm = "0.29"`, `serde = { version="1", features=["derive"] }`, `serde_json = "1"`, `rand = "0.10"`, `rand_xoshiro = "0.8"`, `thiserror = "2"`, `anyhow = "1"`, `pyxel = { git = "https://github.com/kitao/pyxel", rev = "66c3a9f48fa9038f9bde0278f0b44f28bd9af47b", package = "pyxel-core", features = ["sdl2_static"] }`; dev `tempfile = "3"`. No `midir`. Prefer `ratatui::crossterm` if ratatui re-exports it; if a direct dependency is kept, pin the version ratatui uses so event types are compatible.
2. **Model** (`src/model/`): song and library structs, template wrapper, serde, ids, layouts, note enums, validation, defaults conversion, settings file. Copy the four source JSON files (`generator.json`, `rhythm.json`, `tones.json`, `patterns.json`) into `assets/defaults/` and embed them with `include_str!` for the built-in library construction (checked by seam 9).
3. **Storage** (`src/storage/`): song and template load/save, atomic writes, built-in library construction.
4. **Compiler** (`src/tracker/compile.rs`, `src/tracker/range.rs`): port `sounds.py`, range slicing; fixture parity tests.
5. **Generator** (`src/generator/`): port Python; N bars; chord tiling; repeat sharing; pattern splitting; one-bar generation; tests.
6. **Audio** (`src/audio/`): pyxel headless init, compile/play/stop/position, silent fallback, the current step view.
7. **UI shell** (`src/ui/`): shell, strip, Songs, Configs, Export.
8. **Song page and overlays** (`src/ui/song.rs`, `src/ui/tracker.rs`, `src/ui/generator.rs`, `src/ui/widgets/`): song, tracker, generator.
9. **Library pages** (`src/ui/library/`).
10. **Integration**: load/generate/save/export end-to-end; manual TUI pass.

### Module layout

```
src/
  main.rs              terminal setup/restore, event loop skeleton, wiring only
  model/               song, library, template, settings, ids, layouts, validation, defaults conversion
  storage/             song/template load-save, atomic writes, built-in library construction
  tracker/             compile.rs, range.rs
  generator/           ported algorithm, N-bar chord tiling, splitting, one-bar generation
  audio/               pyxel init, play/stop/position, silent fallback, current step view
  ui/                  shell, piano strip, songs, configs, export
  ui/song.rs
  ui/tracker.rs
  ui/generator.rs
  ui/widgets/          shared widgets (table, text field, confirm dialog)
  ui/library/          presets, chords, bass, drums, rhythms, tones, instruments
assets/defaults/       generator.json, rhythm.json, tones.json, patterns.json
tests/fixtures/        compile fixture input and expected output
tests/                 integration tests; unit tests live beside their module
```

Split along these seams, not by line count; the repository's file-size and one-responsibility rules apply. The bundled defaults in `assets/defaults/` are embedded at compile time and used in memory; nothing is written to disk from them.

### Critical files and anchors

- `C:\development\github\8bit-bgm-generator\src\generator.py` — algorithm to port; keep function names/semantics; 8-bar constants are lines 35 and 485.
- `C:\development\github\8bit-bgm-generator\src\sounds.py` — `compile`/`putNotes` contract for `music.json`; 4×5 channel format.
- `C:\development\github\pyxel-tracker\editor.py` — tracker layout, keymap (`dict_playkey`), note entry, tone editor, params popup, range/undo/copy behaviour, piano strip.
- `C:\development\github\8bit-bgm-generator\src\generator.json`, `rhythm.json`, `tones.json`, `patterns.json` — built-in library source data.

## Testing Decisions

Good tests assert **observable behaviour through public seams**: what a rendered frame contains, what an input does to visible state, what a function returns for given input, and what a change leaves untouched. No test pins internal structure or individual glyph coordinates beyond a named row band.

Seams, highest first:

1. **Whole-shell render** — render into `TestBackend` and, iterating the screen registry (not a hardcoded list), assert the strip's rows appear above the hint row on every screen, including the tracker, generator and help overlays; assert overlay content ends above the strip; assert the tab labels, the Songs/Configs table headers, the pattern table rows, the tracker grid cells and the help text render without panic. It also asserts the status line shows app name, filename, dirty marker, BPM/slot/step and audio state (story 46), and that exactly one strip/piano is rendered on the tracker screen (story 88), and renders a 28-row frame asserting the bar row drops the drum abbreviations while the range bars remain. A new registry entry without strip support fails this test.
2. **Shell layout** — a pure function `(frame_area) -> { content, bar_row, sharp_row, white_row, hints }` covering heights 30+ and 29, 28 and the two-key-row floor, asserting the exact ladder: 30+ has bar/sharp/white/hints; 29 has no hints; 28 has no hints while bar/sharp/white remain; 27 and below drop the bar row while both key rows remain. Row rectangles only; it has no duty to model the drum labels.
3. **Input at the shell boundary** — key events and mouse clicks in, app state out: octave changed and clamped, arrows dimmed at the ends, audition emitted for the right note and tone, no step written, no dirty flag, tracker cursor unmoved, audition refused during both the transport and the tracker's own pattern loop. It also proves `[`/`]` wraps across all five tabs (story 45), a click on the strip while a dialog is open does nothing (story 76), and typing into a name field follows the single-line editor keys (story 50).
4. **Strip geometry and hit-testing** — `(area, input_octave, song_name, melody_low: Option<u8>, preset_low: Option<u8>, instruments, step: Option<&StepView>, previous: &MarkerCells, cursor: Option<(Lane, Option<u8>)>) -> key rects, input-band span, range-bar spans, song-name span, drum labels with the highlighted one, marker cells, echo cell`, where `MarkerCells` is the map of lane → cell carried across frames: a `Pitch` sets the lane's cell, a `Hold` keeps the previous cell, a `Rest` clears it, and `step: None` returns no markers while leaving `previous` untouched. `melody_low` wins over `preset_low`; `preset_low` is used only when no song is open. Also `(strip_layout, cell) -> key note | octave-down | octave-up | none`. Covers the band being exactly `12*o ..= 12*o+11` at octaves 0, 2 and 4, `<<`/`>>` never overwriting keys, the sharp-over-white cell resolving to the sharp, the song name truncating and hiding, and drum hit-testing returning `none`. The echo cell is returned for a cursor on a pitched lane with a note, is drawn last (winning over a playback marker on the same key), and is absent for a drum-lane or empty-cell cursor; the song-name span follows title-else-filename (story 77).
5. **Fake audio backend** — audition goes through the audio trait. A recording fake proves which note, tone or instrument was requested, proves no request during playback, and proves silent mode yields no request, and proves changing an ADSR field emits a preview request (story 89), and that an instrument preview requests the instrument together with the fallback tone and walks the sweep in order.
6. **Settings round-trip** — temp directory via the injected path: persistence, and missing, corrupt, wrong-version and out-of-range files each yielding the default without an error.
7. **Compiler parity fixture** — a committed input fixture and a committed expected file, `tests/fixtures/compile_expected.json`, generated once by running the Python `sounds.compile` from `8bit-bgm-generator/src` on a fixture song (two arrangement slots, each a 16-step pattern, speed 240, beat 48, tick 3, melody+bass, tone ids 0/7, volumes 6/7, gates 14/14, a few notes, one all-rest lane asserted to stay a per-tick `r` run, never a shortened `r`; slot 0 sets its step-0 lane controls and a step `speed` override, and slot 1 omits its step-0 controls so the fixture asserts cumulative lane and timing state across the slot boundary). The Rust test only compares the compiler's output against that file; it never invokes Python, so the test suite has no Python dependency.
8. **Schema round-trip** — load/save a template and a song, including a pattern with two `chord_spans`, and every lane object serialized with an explicit `note` (`null` for a hold); assert byte-identical JSON after a second round-trip (canonical key order via serde); a drum pattern's `null` hold cell round-trips as `null` (the source string `"0"` converts to `null`).
9. **Defaults** — assert counts 8 presets, 24 chords, 8 bass, 8 drums, 63 rhythms, 16 tones, 6 instruments.
10. **Generation** — seed 42, bars 12, a progression with a `repeat` span: arrangement length 12, repeated bars share pattern ids, for every span except the final one and except `repeat` spans, every pitch class that the span's mask marks `1` appears in the melody or the sub lane (matching `check_melody`'s fire-on-change rule), all pitches 0..59, same seed produces identical JSON, different seed changes the result. Also assert the mid-bar case: built-in progression 5 (`VIm - IV - V - I`) at bar 3 yields a pattern whose `chord_spans` has two entries at `loc 0` and `loc 8`, and regenerating it produces a deterministic one-bar result (the same seed reproduces that result), not equality with the original split bar. Assert the bounded bass search: a mask such as `010000000900` with degree `1` returns `GeneratorError::NoValidBass` and does not panic. Assert an all-rest melody/bass (or all-rest rhythm/bass library) sub scan terminates with no hang. Assert Generate pattern into a `{sub,drums}` song with the `{reverb}` layout stores `layout: Some({reverb})` and plays reverb. Assert an empty tone library makes generation fail with `GeneratorError::NoTone` rather than emit a dangling tone id, and that the generated bass/drums lanes fall back to the first tone id when 7/15 are absent. Also assert back-fill with a user progression whose first entry has `loc > 0`: the first span starts at step 0, a later cycle's first span starts at its own absolute `loc` (no per-cycle reset), and the previous cycle's last span extends to the next cycle's first entry.
11. **Sharing toggle** — `share_identical=false` yields one definition per non-repeat bar; `true` collapses identical bars.
12. **Tempo overrides** — a step override changes the compiled tick offset and playhead time; generating with 3/4 and 1/8 writes `beat = 36` and `tick = 6` (not 48/3); a layout override that disables a previously active lane silences it, and a channel remap does not inherit the other lane's tone/volume/note state.
13. **Play range** — slicing matches the source `range_sound` for a shortened tone string, and the play/seek seam carries `slice_start_tick` and `seek_tick` separately: slot-range play passes `0, 0`, the tracker's slice starts at `<<` and seeks to the cursor, and the loop restarts at the slice start.
14. **Save independence** — tempdir: edit a library item in an open song; Save writes only the song file with its embedded library, and no template file changes. `Save from song` writes the template; `Apply to song` changes only the song's library, marks it dirty, and is undone by one undo step; a template lacking a tone id 20 or drum key 7 the song uses is refused with the missing ids/keys named and state unchanged.
15. **Library reference block** — deleting a tone used by the open song's patterns is blocked and names them; deleting an instrument named by a library drum pattern's digit is blocked; deleting a tone, chord, bass or drum item named by a library preset is blocked; deleting an unreferenced item succeeds; Reset library to built-ins restores the built-ins at ids `0..n-1`, keeps custom items with ids `>= n`, never blocks, and leaves every reference resolving.
16. **Self-contained open** — copy a song alone into an empty tempdir; it opens, compiles, plays and exports with no other file present; `Apply to song` from a template replaces the library, marks the song dirty, and is undone by one undo step; a template missing a referenced tone or drum key is refused and the song is unchanged.
17. **Failure paths** — quitting with a dirty song offers Save / Discard / Cancel and Cancel aborts; export with no slots or no patterns shows the named error and leaves any previous `export/music.json` byte-identical; every invalid-file case in the load list leaves state untouched; the undo stack stops at 100 and copy/transpose add nothing; renaming and deleting a song file through the Songs page updates the list without touching state (story 2); a failed atomic write leaves the previous file byte-identical (story 7).
18. **Song transport and defaults** — a new song yields the preset-0 generator block and `playback` `0/0`; Generate song sets `play_start = 0` and `play_end = arrangement.len() - 1`; `Ctrl+Shift+Backspace` resets to that whole range; removing or moving slots clamps both handles into `0..=len-1` when non-empty, with `start <= end`; an empty arrangement stores `0/0`. Generate song writes the whole form to `generator`, including a valid default `speed` from the source list; Generate pattern writes only the new pattern and its `origin`; both a new song and a Generate song store a valid default speed.

19. **Pattern-pool deletion** — deleting a referenced pattern confirms, removes the definition and every arrangement slot that used it, clamps the play range (`0/0` when the arrangement becomes empty), and leaves no dangling id (story 24); deleting an unreferenced pattern needs no confirmation.

20. **Drums grid editing** — a pure reducer `(basic, final, cursor: (row, step), key, instruments) -> Option<(rows, cursor)>`: a hex key `1`-`9`/`A`-`F` with a matching instrument overwrites the cell and advances (clamped at step 15), a key with no matching instrument returns `None` and moves nothing, `0`/`Space`/`Backspace` write `null`, `Ctrl+C` replaces final with basic as one mutation, and arrow movement wraps across steps and between the two rows. Drive it from the recording audio fake to prove entry writes while playback runs but does not audition, and that an audition fires when playback is stopped. Also assert a click cycle walks hold → existing keys ascending → hold and that a 16-cell row of `null` cells round-trips through save/load.

21. **Pattern previews** — the editor builds a temporary one-slot, one-bar pattern from the focused row: the other four lanes are all `null` holds, the drums lane is the row, its tone is id 15 when present else the first tone, and speed/meter/step come from the open song. The compiled channel for drums carries exactly the row's hits at the row's tick offsets and the other channels carry nothing. Assert the preview replaces a running arrangement, retargets when the row changes, stops on row/item/sub-tab/tab change and `Esc`, and leaves song state, the dirty flag and the undo stack untouched; with the recording audio fake it requests each instrument's wave and sweep at the hit, and with audio unavailable the step playhead still advances and no request is made. Also assert key entry during preview writes the cell without emitting an audition. The Bass preview follows the same rules over the bass lane, resolving degrees through the ported bass step with the song's `transpose` and `bass_quantize`. The Rhythm preview fills only the melody lane from a one-entry rhythm set, and its refusal when the first cell is a hold or the library has no tones is observable, not silent.

**Quality gate.** Every change is done only when this passes, run from the repo root in a `vcvars64` shell because `pyxel-core` builds SDL2 with cmake/MSVC:

```bat
cmd /c ""C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat" && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

Testing approach: `ratatui::TestBackend` rendering assertions plus fixture parity tests for the compiler, with no new harness. Temporary files and ephemeral state only — never a live audio device, never a fixed port.

Manual pass: from a temp cwd, run the binary built from the repo (`cargo run --manifest-path <repo>/Cargo.toml`, or copy the built exe next to the temp folder); create a song, generate 12 bars, press Enter on a shared pattern, edit it, confirm all slots update, save, export `export/music.json`, and reload.

## Out of Scope

- MIDI input anywhere, tracker included. Note entry is the computer keyboard and the strip's mouse audition only.
- A note-block piano roll (pitch axis × time, scrolling, block editing).
- Note entry, drawing or deletion from the strip by mouse.
- Per-screen octave values, or a value derived from the melody range.
- Changing the generator's note-range constants or their meaning, and adding any new note-range field to the library bundle (the preset's existing `melo_lowest_note` stays as it is).
- The source's third (sub-melody) range bar.
- Drum audition keys `1`–`9`/`A`–`F` outside the tracker; the strip shows the labels only.
- Any export other than `export/music.json`: no WAV, no MIDI file, no Markdown, no MML.
- Using `pyxel-core`'s `bgm_generator`.
- Editing a template in place; templates are snapshots written from a song and applied to it.
- A general preferences screen; only the input octave persists.
- A database, project file, or server; the working directory is the store.

## Further Notes

- **Lineage.** This spec folds in the approved `8BIT_BGM_RAT_PLAN.md` (2026-12-06) and the shell-piano-strip spec that preceded it. It carries the plan's content plus the piano strip and the MIDI removal. It is the only design document: where older notes disagree, this spec wins.
- **Generator port discipline.** The Python control flow is the contract. Where this spec is silent, `generator.py` decides. Do not port the Rust `bgm_generator`.
- **Sound compilation.** Compiled sound speed is `1` (120 ticks/second). The `notes` string is a token stream, so slice and index it by tokens; `tone`/`volume`/`effect` are one char per tick. Use the compiler's recorded per-step tick offsets for the playhead and range slicing, never `speed * bar`.
- **Audio state.** `RcSound`/`RcChannel` are `Arc<Mutex<...>>`: create with `Sound::new()`, lock poison-safely, set the sound, and pass it directly to `Channel::play`. Do not use the global sound bank.
- **Document model.** A song is self-contained: its library is embedded and saved with it, one atomic write per save. Templates are optional standalone copies of the library, written from a song and applied to one; no file references another.
- **Strip sources.** The generator draws its strip unconditionally outside its tab branches; the tracker skips it on its help and file screens, so "always present" there is an extension rather than a restoration. The generator's strip is display-only; the tracker's also auditions drums on `1`–`9`/`A`–`F`. This spec unifies the display and adds mouse audition, which neither source app had.
- **Marker provenance.** `saved_playkey` (persist a marker after a short note, clear on rest) exists only in the generator; the tracker keeps no such state. The strip adopts the generator's behaviour.
- **Input octave provenance.** The index matches the tracker's `piano_octave` (default 2, range 0..4), so the existing `<<`/`>>` arrows and `Alt`+`Left`/`Right` keep their meaning; only the row's drawn position is now reflected on a fixed five-octave keyboard.
- **Assumptions and contingencies.** `pyxel-core` builds with `sdl2_static` under `vcvars64`. If the static build fails, switch to `sdl2_dynamic` and install SDL2 2.32.10 development libraries. If audio initialization still fails or headless init panics, catch it at startup, set `audio unavailable`, keep editing and export working, and do not block launch. `share_identical` defaults on; explicit progression repeats always share. `bars` defaults to 8 and maxes at 256. Pattern labels are derived from pool order, not stored, so reordering the pool relabels but does not change arrangement references. Undo is song-snapshot based and covers the whole song, embedded library included; templates are never edited in place, so they need no undo.
- **Manual testing.** The app reads and writes songs, templates and `.bgmrat-settings` in the current directory, so manual passes run with the cwd set to a temp folder. The settings path is injectable so automated tests never need a process-wide `chdir`.
- **Windows build.** Build from a `vcvars64` shell; `pyxel-core` builds SDL2 with cmake/MSVC.
