# 8bit BGM rat

`bgmrat` is a terminal (ratatui) editor for 8-bit game music. It generates and edits
four-channel chiptune songs, stores each song as a self-contained library plus pattern
pool and arrangement, plays them through pyxel, and exports the compiled result as JSON.
The TUI keeps a status line, a tab row, a piano strip and (when the terminal is tall
enough) a hint row around every screen.

## Build and run

```sh
cargo build
cargo run
```

The app reads and writes its files in the **current working directory**, so run it from
the folder whose songs and templates you want to work on.

Audio comes from `pyxel-core`, which builds SDL2 statically; a C/C++ toolchain and CMake
are therefore needed to build the crate. On Windows, build from a shell with the MSVC
environment loaded (for example after `vcvars64.bat`). If audio initialisation fails or
pyxel is unavailable, the app starts with a silent backend: the status line says
`audio unavailable`, the playhead still advances, and editing and export keep working.

## Tabs

The tab row has seven pages on Windows, in this order: **Files**, **Configs**, **Song**,
**Library**, **Export**, **SFX**, **Chat**. On other platforms the Chat tab is hidden and
the row has the first six. All tabs stay visible in the tab row: the active tab is
highlighted, enabled tabs are normal, and currently disabled tabs are greyed out. Switch
with `[` (previous) and `]` (next) among the enabled tabs, wrapping around and skipping
greyed tabs, or by clicking an enabled tab label. In music mode (a song is active) every
tab is enabled except SFX: clicking greyed SFX shows `Open or create an SFX in Files`,
and SFX is entered only from Files with `N` / New SFX or by opening a saved SFX row (dirty
guard first, landing on the SFX tab in Neutral focus). While an SFX is active only SFX and
Files are enabled; all music tabs (Configs, Song, Library, Export, Chat) are greyed and
clicking one or pressing an unbound music key shows `Close SFX to return to music`
without switching, while Files stays reachable. The SFX tab is a self-contained
single-document mode; see SFX below. The Tracker is a content-area overlay opened from
the Song page; the Generator is opened there too, or by applying a Library preset. Help is
a content-area overlay opened from anywhere.

Every screen keeps the status line, tab row and piano strip visible. The status line shows
the app name, the open file (or `untitled`), a `*` when the song is dirty, BPM, the current
slot and step, the estimated play-range duration, the audio state, and a transient message.
The duration sits beside the BPM as `~m:ss` (total minutes may exceed 59; no hour field),
rounded to the nearest whole second with exact halves up, measured over the current play
range with the same shared estimator `get_song_duration` reports — per-step timing
overrides included. It refreshes after every song edit, undo/redo restore and
document replacement, and is omitted (never a bogus `0:00`) when there is no open song,
the arrangement is empty, the play range is invalid, or the song does not compile.

The BPM is the effective tempo at the slot and step shown beside it: while playing it
matches the playhead in the song, the tracker or a library preview; when stopped it is
arrangement slot 0 step 0, falling back to the song default when the arrangement is empty
or that slot's pattern is missing, and `-` when no song is open. While an SFX document is
active the status line instead shows the SFX name (or `untitled`), its dirty `*`, `SFX
<voice>/<count>`, `valid` or `invalid`, `playing` or `stopped`, `BPM` (the effective tempo at the
cursor or playback row while grid-synced, otherwise the shared tempo, `mixed` or `-`),
`row <row>/<total>` only while grid-synced or `stale` otherwise, the audio state, and the
transient message after ` | `. When the line is wider than the terminal, the leading status
text is elided with `…` so the transient message stays visible. Below 30 terminal
rows the hint row is dropped; below 29 the drum abbreviations go; below 28 the
range-bar row goes. The two piano key rows never drop.

### Files

The Files tab lists the `<name>.bgmrat` songs and saved `<name>.bgmrat-sfx` SFX files in
one table, songs first and then SFX, each group sorted case-insensitively by name. Columns
are name (song title or file name for songs, file name for SFX), kind (`song` or `sfx`),
BPM, bar count, pattern count and modified time; SFX rows show `-` for BPM, bars and
patterns without parsing the files. It is the place to open or create either document
kind, to save the active document, and to rename or delete either kind. A saved SFX row
can be renamed or deleted with no active SFX document, and opening it enters SFX mode.

- `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` move the selection.
- `Enter` opens the selected song or saved SFX. It first guards the active document (the
  song in music mode, or the active SFX while SFX is active) with a Save / Discard /
  Cancel prompt when dirty; Cancel stays on Files with the document untouched. Opening a
  song while an SFX is active loads the song first, then drops the SFX and activates the
  Song tab with music tabs re-enabled. Opening an SFX while a song is active loads the
  SFX first, then drops the song and activates the SFX tab in Neutral focus; opening
  another SFX swaps the active document and lands on the SFX tab in Neutral focus. A
  failed load shows an error status and leaves the originating tab and active document,
  dirty state, scoped state and file binding untouched.
- `n` opens a new song on the Song tab guarded by the active document's dirty guard;
  `N` opens a new untitled SFX on the SFX tab in Neutral focus, guarded the same way.
  While an SFX is active, `Ctrl+N` is New SFX; in music mode it is New Song.
- `F2` renames the selected song or saved SFX file, and `Del` (`Delete`) deletes the
  selected row after a confirmation (`Delete song <name>?` or `Delete SFX <name>?`).
  Renaming the open file rebinds it; deleting the open song leaves an untitled dirty
  song, while deleting the open SFX clears its filename/saved binding and keeps the
  editor open and dirty in SFX mode. Deleting an inactive row only updates the list.
  `F5` rescans the song and SFX lists, keeping the selection on the same file or clamping
  it.
- The button row runs `New Song`, `New SFX`, `Open`, `Save`, `Save As`, `Rename`,
  `Delete` and `Refresh`. `New Song` and `New SFX` follow the same guard and destination
  rules as `n` and `N`. `Open` opens the selected row, `Save` writes the active document
  (the song or the active SFX, asking for a name when untitled), and `Save As` always asks
  for a name for the active document. The list refreshes after open, new, save, rename
  and delete mutations; SFX rename and delete work in music mode through the stateless
  workspace SFX path.
- Click a row to select it, click a button to run it, and scroll the wheel over the table
  to move the selection; the mouse buttons act on the selected row.
- Renaming or deleting an inactive file never mutates the open document, its dirty flag
  or its filename. While Files is focused with an SFX active, the status line keeps
  describing that active SFX document.
- Files is the only file picker: the in-SFX `Ctrl+O` picker is gone and `Ctrl+O` is
  unbound. Opening, creating, saving, renaming, deleting and refreshing saved SFX files
  all run through this table, with the same dirty guards and active-binding rules.

### Configs

The Configs tab lists the `<name>.bgmrat-config` template files with the counts of their
seven library lists and their modified time. A template is a snapshot of a song's library;
it is never opened as a document.

- `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` move the selection.
- `n` creates a new template from the built-in library. `s` writes the open song's
  current library over the selected template, and `a` applies the selected template's
  library to the open song.
- `F2` renames the file, `Delete` deletes it after a confirmation, and `F5` rescans.
- The button row carries `New`, `Save from song`, `Apply to song`, `Rename`, `Delete` and
  `Refresh`. `Save from song` needs an open song; `Apply to song` refuses a template whose
  ids the open song cannot resolve and reports why on the status line. While the song's
  pattern pool is non-empty, `Apply to song` is also refused — on the status line, telling
  you to clear the pattern pool first, with no undo step pushed and no dirty flag set —
  when applying would add, remove or edit a chord progression (the same ids with equal
  name, bars and entries count as identical, list order aside; a name-only change counts
  as an edit). When the progressions are identical the template applies and its non-chord
  changes still take effect, and with an empty pool `Apply to song` works exactly as above.
- Click a row to select it; click a button to run it. Wheel scrolling moves the selection.

### Song

The Song tab is the arrangement view for the open song. It shows the pattern pool on the
left and the arrangement on the right, with a play-range strip above the arrangement. With
no song open it only shows a prompt to open or create one.

The header reports the pool size, the arrangement length, `BPM <bpm>` (the song-default
BPM), the play range and whether looping is on. Focus starts on the pattern pool; `Tab`
switches between the pool and the arrangement. Entering the arrangement while the song is
playing stops playback and focuses the arrangement, whether by `Tab` from the pool or by
clicking an arrangement row (press `Space` to resume); starting playback moves an
arrangement focus back to the pool. `Tab` from the arrangement back to the pool is always
allowed.

- `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` move the selection inside the focused
  pane.
- `Enter` opens the selected pool pattern, or the pattern in the selected arrangement slot,
  in the Tracker.
- `p` replaces the reference in the arrangement slot at the cursor with the selected pool
  pattern; `Shift+P` inserts it as a new slot there.
- In the arrangement, `d` duplicates the focused slot as another reference (with the
  pool focused, `d` toggles the drums regen row instead; see below).
- `Delete` deletes the selected pool pattern (with a confirmation when the arrangement still
  uses it) or removes the focused arrangement slot.
- `Space` starts or stops playback of the play range; `l` toggles looping.
- `t` cycles the song-default BPM up through 80, 92, 104, 120, 133, 150, 171, 184
  (wrapping) and `Shift+T` cycles it down, from either pane. The press changes only the
  song default — patterns inheriting it follow, explicit per-pattern overrides stay put —
  is one undo step, marks the song dirty, clears the stored generator preset to manual,
  shows `BPM <n>`, and stops song playback if it was playing (press `Space` to restart at
  the new tempo).
- `c` copies the selected pool pattern to a new pattern ending in `*`; `n` appends a
  new empty pattern.
- `F2` renames the selected pool pattern, whichever pane has focus, prefilled with its
  current name. `Enter` commits the trimmed name (printable ASCII, at most 64
  characters; an empty name is refused inline) and `Esc` cancels. A rename is one undo
  step, marks the song dirty, and shows in the pool row and every arrangement slot
  using the pattern. With an empty pool, `F2` does nothing.
- `g` opens the Generator for the whole song and `Shift+G` opens it for one pattern; a
  Library preset's `Apply` action also opens the song form, and the pool's `Generate`
  button opens the pattern form; `e` jumps to the Export tab.
- `i` opens the read-only pattern-info popup for the selected pool pattern.
- With the pool focused, `b`/`B` toggles the selected generated pattern's bass regen
  row and `d`/`D` toggles its drums regen row. Toggling only stores the choice: the
  pattern's steps stay unchanged until the next regeneration or rebuild applies it.
  Each toggle is one undo step, marks the song dirty, and shows a status message
  naming the lane, the new row and the need to regenerate. Hand-made patterns (no
  generator origin) ignore both keys.
- `Ctrl+Left` and `Ctrl+Right` set the play-range start and end to the cursor slot.
- `Ctrl+Up` / `Ctrl+Down` move the focused pool pattern or arrangement slot up or down.
- `Ctrl+Shift+Backspace` resets the play range to the whole arrangement.
- Above the arrangement, drag the `S` and `E` handles to move the range ends. Dragging a
  range handle while the song plays stops playback; press `Space` to resume. When the two
  handles overlap on one cell, dragging that cell left moves `S` and right moves `E`, so a
  collapsed range can be dragged back open; click a pool row or arrangement row to
  select and focus that pane.
- The action buttons follow the focus: the pool offers `New`, `Copy`, `Generate`,
  `Regenerate`, `Delete`, `Info` and `Open`; the arrangement offers `Insert ref`,
  `Replace`, `Duplicate`, `Regenerate`, `Remove` and `Open`. `Generate` opens the
  Generator targeting one new pattern; `Regenerate` (or `r` with the pool focused) opens
  the Regeneration overlay for the selected pool pattern, and with the arrangement
  focused the same button or `r` opens it for the selected arrangement slot.

Pattern and arrangement mutations push undo snapshots; copying a pattern and changing the
loop or play range do not.

#### Pattern info popup

With the pool focused, `i` (or the `Info` button) opens a read-only popup describing the
selected pattern: its generator origin and seed, progression and stored entry, preset,
speed, meter and step, bass and quantize, drums, tones, melody settings, transpose, layout,
share-identical setting and every chord span (each span line as
`chord step <n>  <symbol>  base <b>`, the shared sorted chord symbol). It always shows what the pattern actually
plays at step 0 as `effective tempo <bpm> bpm  <meter> 1/<step>` — for hand-made patterns
too — resolving the song defaults through any step-0 override, while a generated pattern's
origin `speed`, `meter` and `step` lines stay as the frozen generation provenance. For a
generated pattern the line after progression shows the entries stored on its generator
provenance when the pattern was generated: `entry <n>` for one stored entry and
`entries <n>, <m>` for several (1-based,
ascending). Generate pattern stores exactly the entry selected in the Generator form, and
Regenerate, Regenerate same seed and Rebuild accompaniment carry the stored entries
forward unchanged. Generate song stores, on each pattern it creates, the distinct
entries contributing to the creating bar — every entry when a bar spans an entry
change — and repeat or identically shared bars leave the creating bar's list on the
shared pattern unchanged. The line reads `entry unknown` when no entries are stored (including
patterns from older files), when the origin progression can no longer be resolved, or
when any stored index falls outside that progression; entries are stored, never inferred
from the pattern's spans. For a generated pattern the bass line reads
`bass <id>  <name>  quantize <q> · regen row <basic|final>` and the drums line reads
`drums <id>  <name> · regen row <basic|final>`: the marker names the row the next
regeneration or rebuild will read, not necessarily the row already in the current steps.
A hand-made pattern keeps its no-generator-settings line with no regen-row marker. It
changes nothing and sets no dirty flag. `Esc`, `Enter` or `i` closes it, and no other
key or mouse event reaches the page while it is open.

#### Warnings

Warnings are informational and never block editing or fix anything. With the pool
focused, `w` (or `W`) opens a read-only `Warnings` popup; `Esc` or `w` closes it and
keyboard editing stays unblocked while it is open. Like the pattern-info popup it
blocks page mouse input while open; the piano strip stays live. The popup has two
sections:

- `Analysis` — the live shared-analysis warnings of the current song, one line per
  warned pattern in the exact wording `analyze_song` reports (`pattern <id> (<name>):
  melody lane empty`, `single-pitch melody`, `sparse melody (<n> onsets)`, or
  `concentrated melody (all onsets in steps 0-4)`), followed by `loop seam: <warning>`
  when a looping play range ends and starts on the same decoded chord. These lines
  always reflect the live document.
- `Latest generation` — the warnings of the most recent successful warning-bearing
  Generate song, pattern regeneration or arrangement-slot regeneration (from the GUI
  or the API, including inside `apply_ops` batches, last warning-bearing inner result
  winning), listed verbatim and kept until the next such result or until a song
  replacement/open/new, song close, or undo/redo clears it; an empty warning list
  shows `none`. Generate pattern and Rebuild accompaniment leave the section
  unchanged, and dry-run previews never touch it.

When both sections are empty the popup body shows only `No warnings`.

The Song page surfaces the same analysis in place: warned pool rows show a `!` suffix
on their label cell (for example `01!`), refreshed live after every edit, and a
looping seam adds a `loop seam: <warning>` line under the Song header. After a
Generate song the status line reads `Generated song — <n> warning(s) (w)` when the
result carried warnings (singular `warning` for one) and plain `Generated song` when
it carried none.

### Library

The Library tab edits the open song's embedded library. It has seven sub-tabs, in order:
**Presets**, **Chords**, **Bass**, **Drums**, **Rhythms**, **Tones**, **Instruments**. The
page is split into sub-tabs, an item list, an editor and an action bar.

With no song open the page is read-only: you can switch sub-tabs and move focus, and the
editor says to open a song to edit its library.

Focus cycles through the four surfaces with `Tab` (forward) and `Shift+Tab` (backward):
sub-tabs, list, editor, actions.

- **Sub-tabs:** `Shift+[` / `Shift+]` switch pages from any focus (sub-tabs, list, editor
  or actions); `Down` or `Enter` moves to the list; `Up` moves to the actions. Click a
  sub-tab label to switch.
- **List:** `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` move the selection. `Enter`
  moves to the editor. `a` adds an item, `F2` focuses the name row for renaming, and
  `Delete` deletes the item. `Left` returns to the sub-tabs and `Right` moves to the editor.
  `Ctrl+Up` / `Ctrl+Down` reorder the selected item. Click a row to select it.
- **Editor:** the row scheme belongs to the sub-page (below). A click focuses a form row.
  Name rows use the shared name editor: type to insert, plus `Backspace`, `Delete`, `Left`,
  `Right`, `Home`, `End`; `Enter` commits, `Esc` cancels. Names accept ASCII letters and
  digits, space, `-` and `_`, capped at 64 characters. On Bass, Drums and Rhythms, `p`
  toggles a one-bar preview of the focused grid row.
- **Actions:** `Left` / `Right` select a button and `Enter` or `Space` runs it; `Up` goes to
  the list and `Down` to the sub-tabs. Click a button to run it. Delete is refused with a
  message when the item is still referenced by the open song.
- **The buttons** are `Add`, `Copy`, `Delete`, then `Preview` on Bass/Drums/Rhythms, then
  `Apply` on Presets, and always `Reset`. `Add` appends a new item with defaults, `Copy`
  duplicates the selection under a new id, `Preview` toggles the one-bar preview, and
  `Reset` restores the built-in library entries while keeping custom items. While the
  song's pattern pool is non-empty, `Reset` is refused under the same conditions as
  `Apply to song` — when restoring the built-ins would add, remove or edit a chord
  progression, including merely restoring a built-in progression's name — with the
  clear-the-pool-first message in this page's inline error field, no undo step pushed and
  no dirty flag set; identical progressions (list order aside) let `Reset` proceed with
  its non-chord changes, and with an empty pool it works exactly as above.

#### Presets

Rows: `name`, `speed`, `chord`, `bass`, `bass quantize`, `drums`, `melody tone`,
`sub tone`, `lowest note`, `density`, `use 16ths`, `layout`. `Up` / `Down` move through the
rows; `Left` / `Right` cycle a field's value or toggle a boolean (and `Enter` also toggles
`use 16ths`). The `Apply` action loads the selected preset into the Generator form without
generating: it opens the Generator for the song if it is closed and reports
`Applied <name>`.

#### Chords

The item list prefixes each progression with its stable id, the number the Generator's
chord fields show.

Rows: `name`, `bars`, `entries`. `bars` is entered digit by digit: `Enter` starts a draft,
digits accumulate, `Enter` commits and `Backspace` zeroes the draft; `Esc` cancels. A shrink
that would cut an entry or a repeat/source span is refused with a message.

Each entry row shows its mask with the shared sorted chord symbol (`209019030909 C`,
`Dm7`-style, matching the API and CLI) instead of the old Roman-numeral prefix; `repeat`
rows still read `repeat -> <bar.step>` and an entry without a mask still reads `invalid`.
The `entries` row is a small grid: the entry's start step, its kind, and twelve note-role
cells. `Up` / `Down` select an entry; `Left` / `Right` move across the columns (on the kind
column of a repeat entry they choose the repeat target). `a` adds an entry and
`Delete` removes one. `Enter` on the step column starts or commits a step draft; `Enter` on
the kind column toggles the entry between its own notes and a repeat of an earlier entry;
`Space` cycles a note role. Role shortcuts are `0` unused, `1` required, `3` tone, `9`
extension, and `2`/`r` root; `Backspace` clears a role (or zeroes the step draft). Clicking
a role cell cycles it.

While the song's pattern pool is non-empty, chord progressions are locked: adding, copying,
renaming, deleting and reordering progressions, changing `bars`, and every entry edit
(adding and deleting entries, toggling an entry's kind, changing a repeat target or a step,
and mask changes, including any resulting base change) is refused with a message in the
Library's inline error field telling you to clear the pattern pool first. A refused edit
changes nothing, pushes no undo snapshot and does not mark the song dirty. Browsing still
works while locked — selecting progressions and entries, switching sub-tabs and opening
item and editor views — as do the previews on the Bass, Drums and Rhythms sub-tabs and
every other Library page. Clearing the pattern pool unlocks chord editing; with an empty
pool all of the above works as described here, including the reference guards that refuse
deleting a progression still used by the generator or a preset.

#### Bass

Rows: `name`, `basic`, `final`. The two grid rows are sixteen cells. `Up` / `Down` switch
between `basic` and `final`; `Left` / `Right` / `Home` / `End` move the column. `1`–`4` set
that scale degree and advance, `0` sets a rest and advances, `Space` clears the cell and
advances, and `Backspace` clears and moves left. `Ctrl+C` copies `basic` over `final`.
Clicking a cell cycles it (`none` → `1` … → `4` → rest → `none`) and right-clicking clears
it. `p` previews the focused row.

#### Drums

Rows: `name`, `basic`, `final`, each grid sixteen cells. `Up` / `Down` switch rows;
`Left` / `Right` / `Home` / `End` move. Hex digits `1`–`F` write that instrument key and
advance; `0` or `Space` writes a hold and advances; `Backspace` writes a hold and moves
left. `Enter` auditions the current cell, and `Ctrl+C` copies `basic` over `final`. Clicking
a cell cycles through the library's instrument keys and right-clicking clears it. `p`
previews the focused row.

#### Rhythms

Rows: `name`, `grid`, a sixteen-step row. `Left` / `Right` / `Home` / `End` move. `0` writes
an onset and advances, `-` or `r` writes a rest and advances, `Space` writes a hold and
advances, and `Backspace` writes a hold and moves left. Clicking a cell cycles it and
right-clicking clears it. `p` previews the row; a rhythm whose first step is a hold cannot
be previewed.

#### Tones

Rows: `name`, `wave`, `attack`, `decay`, `sustain`, `release`, `vibrato`. `Up` / `Down`
move through the rows (wrapping); `Left` / `Right` cycle the wave or adjust a numeric value;
`Space` auditions with the current strip note; digits type a number on the numeric rows;
`Backspace` zeroes a number (and resets the wave to pulse). The name row uses the shared
name editor.

#### Instruments

Rows: `key`, `abbr`, `name`, `wave`, `note sweep`, `decay`, `sustain`, `velocity`. `Up` /
`Down` wrap through the rows. On `key`, `Left` / `Right` move to the next free key and a hex
digit `1`–`F` sets it; a key still referenced by the open song or already taken is refused.
`abbr` and `name` are name rows. `wave` cycles with `Left` / `Right`. On `note sweep`,
`Left` / `Right` select a pitch, `+` duplicates it after the cursor, `Delete` removes it
(one pitch always remains), and digits type a pitch in `0..59`. `decay`, `sustain` and
`velocity` are numeric rows. `Space` auditions on the wave, sweep and numeric rows.

### Export

The Export tab compiles the open song and writes the result to `export/music.json`. It
shows the output path, duration, channel count, bar count, pattern count and the last
export result. `Enter` or the `Export music.json` button runs the export.

Compilation timing is per-pattern: every arrangement slot starts from the song-default
timing (speed, meter and step note), with the compiler's fractional carry and each
channel's tick phase reset together, while a slot's own speed or step overrides persist
through its later steps. Musical lane state (tone, volume, gate and the layout-change
reset) still carries across slots as before, and tracker audition of a single pattern
agrees with
its slot in song playback. This deliberately diverges from the Python source's
cumulative cross-slot timing accumulation; existing song files are unchanged and need
no migration.

The export is refused with a message when no song is open, when the arrangement or the
pattern pool is empty, or when the song does not compile. The write is atomic, so a failed
export leaves any previous `music.json` untouched.

### SFX

The SFX tab edits one self-contained sound effect in its own workspace folder. It opens
editor-first: a header line (two lines on terminals narrower than 100 columns), a
multiline MML pane for the selected voice, a continuous scrollable tracker grid with one
note/command column group per voice, and a shared status line, piano strip and hint row.
The header shows `SFX`, `<name>.bgmrat-sfx` or `untitled`, a `*` when dirty, `voice
<selected>/<count>`, `valid` or `invalid`, `focus neutral`, `focus text` or `focus grid`,
the shared `tempo` (`<bpm>`, `mixed` or `-`), the grid `res` (`1/L` or `-`), the entry
`oct`, and `loop on|off`. An invalid selected voice adds a red `Error: voice <n>:
<message>` line.

The app holds **one active document at a time: either a song or one SFX**. SFX mode is
entered from Files with `N` / New SFX or by opening a saved SFX row; with a song active
this runs the usual Save / Discard / Cancel dirty prompt when the song is dirty (Cancel
stays on Files), loads and validates the SFX before dropping the song and every
song-scoped state (library caches, tracker/generator state, music undo, chat binding and
pending music transport), and opens it in Neutral focus. While SFX is active, every
music tab, music shortcut, Configs/Chat function, song transport and song API operation
is blocked with the status message `Close SFX to return to music`; clicking a greyed tab
or an unbound music key shows the same message, while Files stays reachable and `[` / `]`
cycle between SFX and Files in Neutral and Grid focus. From Files, opening a song row
runs the dirty-SFX guard, loads the song first, then drops the SFX and activates the
Song tab; opening another SFX row guards the dirty SFX and swaps documents in Neutral
focus. Closing the SFX (`Ctrl+W`, after its dirty guard) drops it and restores
startup-style music state: a fresh unsaved song on the Song tab with the existing
Files-tab load/new workflow. Quitting (`Ctrl+Q`) guards a dirty SFX and then exits; it
does not switch back to music.

#### Saved files and validation

A saved SFX lives in `<workspace>/sfx/<name>.bgmrat-sfx` as plain UTF-8 JSON (never
gzipped), one file per asset:

```json
{
  "format": "8bit-bgm-rat-sfx",
  "version": 1,
  "voices": ["t120 c4 d4", "r4 e4"]
}
```

- `format` must be `8bit-bgm-rat-sfx`, `version` must be `1`, and `voices` must be an
  array of 1–4 strings, one Pyxel MML string per voice (one Pyxel `Sound`/channel). Unknown
  extra top-level fields are ignored for forward compatibility; missing or wrongly typed
  fields, wrong format/version, a voice count outside 1–4, non-string voices and invalid
  MML reject the load. A failed load leaves the active document, binding, dirty flag,
  history and view state untouched and reports the error.
- The SFX list scans only the `sfx/` folder for `.bgmrat-sfx` files, sorted
  case-insensitively; a missing `sfx/` folder is an empty list. Reading or listing is
  independent of song, template and settings files.
- Saving validates every voice first, then writes atomically through a temporary file and
  rename; a failed save leaves the previous file byte-identical. Names follow the shared
  workspace rules with SFX wording: not empty, no leading or trailing whitespace, not `.`
  or `..`, no `/` or `\`, no trailing dot, at most 248 characters, no control characters
  or `: * ? " < > |`, and no reserved device names (`CON`, `NUL`, `COM1`, ...).
- Opening a saved SFX shows its authoritative MML texts with an empty **stale** grid at
  resolution `-` until you run Convert to grid; opening never auto-converts or rejects
  valid text. New starts with one empty voice and an in-sync empty grid at
  resolution `1/16`. New, Open and Close reset loop off and the SFX entry octave to `O4`.

Every voice string is validated by Pyxel's public `Sound::set_mml` parser, so only Pyxel
MML is accepted and errors are Pyxel's exact `MML:<pos>: <message>` text (surfaced as
`voice <n>: MML:<pos>: <message>`). Lowercase spellings Pyxel accepts are valid too
(`t120`, `r4`, `@env1`, lowercase note/command letters). Third-party MML grammar features
(headers, instrument tables, track separators and non-Pyxel commands) are rejected by
Pyxel and therefore by the app. Pyxel's pinned defaults are `T120`, `Q80`, `@0`, `V100`,
`K0`, `Y0`, `O4`, `L4`; ranges are `T>=1`, `Q0..100`, `@>=0`, `V0..127`, `K` semitones,
`Y` cents, `O-1..9` and length divisors dividing 192. An invalid draft stays editable in
memory, but Convert to grid, Play, Save, Save As and Export refuse with the error until
it is fixed.

#### Keys and editing

| Key | Action |
| --- | --- |
| `Ctrl+S` | Save the active SFX (an untitled SFX opens the `Save SFX as` prompt) |
| `Ctrl+Shift+S` | Save As, prefilled with the bound name; an existing other name asks `Overwrite existing SFX <name>?` with `Overwrite` / `Cancel` |
| `Ctrl+N` | New untitled SFX, dirty-guarded; resets focus to Neutral, loop and entry octave |
| `Ctrl+E` | Export the MML assets (see Export below) |
| `Ctrl+G` | Convert all voices to the grid |
| `Ctrl+B` | Edit the shared start tempo (also click the SFX header) |
| `Ctrl+T` | Trim the selected voice's end to the grid cursor row plus one |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo across every SFX edit |
| `F2` | Rename the active saved SFX (untitled shows `save first`); in Files, rename the selected song or saved SFX row |
| `F5` | Play / Stop the active SFX |
| `F6` | Toggle loop (runtime only) |
| `F7` / `F8` | Add an empty voice (max 4) / remove the selected voice (min 1) |
| `Ctrl+1..4` | Select an existing voice from either focus |
| `Ctrl+W` | Close the SFX (dirty-guarded) and return to fresh music state |
| `Ctrl+Q` | Quit after the SFX dirty guard |
| `Tab` | Cycle focus Neutral → Text → Grid → Neutral; `Shift+Tab` reverses the ring |
| `Alt+Left` / `Alt+Right` | Lower / raise the SFX entry octave `O-1..O9` (also the strip `<<`/`>>` arrows) |
| `?` | Open help in Neutral and Grid focus; in Text focus and the command overlay `?` types |
| `[` / `]` | Type in Text focus and the command overlay; in Neutral and Grid focus they cycle the enabled tabs between SFX and Files |

The in-SFX picker is gone: `Ctrl+O` is unbound and opens nothing. Everything it did
(open or switch with dirty guards, rename, delete, refresh) lives in Files row actions
with the same underlying rules.

Every entry, New SFX and Open starts in Neutral focus; switching between SFX and Files
preserves the current SFX focus state, and the text-pane cursor appears only in Text
focus. In Neutral focus no key reaches the text pane or grid: printable characters,
`Enter`, `Backspace`, `Delete`, arrows, `PageUp`/`PageDown` and `Home`/`End` are ignored,
paste is ignored, `?` opens help, `[` / `]` cycle SFX and Files, and the non-text SFX
commands plus document shortcuts still work. In Text focus, printable keys insert at the
cursor — including `?`, `[` and `]` — `Enter` inserts a newline, `Backspace`/`Delete`
erase, `Left`/`Right`/`Home`/`End`/`Up`/`Down` move, and `Tab` moves to Grid. In Grid
focus the tracker keys work, `?` opens help, `[` / `]` cycle SFX and Files, `Tab` moves to
Neutral, and bracketed paste is ignored. Bracketed paste inserts multiline MML with
CR/CRLF normalized to LF as one undo step only on the SFX tab in Text focus or inside the
command-cell overlay. Manual text edits immediately mark the grid stale, reset the header
resolution to `-`, lock grid editing and show `Convert to grid first (Ctrl+G)` on refused
grid actions.

- **Convert to grid (`Ctrl+G`)** validates every voice and converts all voices together;
  success shows `Converted to grid`, and any refusal shows per-voice reasons and leaves
  the whole grid stale. Conversion is exact and never quantizes. Positive repeat counts
  expand to their total play count; indefinite repeats (count `0` or omitted) refuse with
  `infinite repeat cannot be converted to grid`. `L` defaults and dotted/duration lengths
  resolve to exact ticks and never appear in a command cell. Same-pitch ties merge into
  one held note; different-pitch legato/slurs become equivalent no-gap gate commands with
  the gate state restored. Written pitches resolve to absolute values `0..=132`; flats
  normalize enharmonically to sharp spelling and the boundary pitch 132 is displayed and
  serialized as `B#9` via `O9 B#`. `K` transposition remains a state command affecting
  sounding pitch only. The row resolution is `1/L` where `L = 192 / gcd(192, every event
  boundary and voice end across all voices)` (ticks per row); an empty SFX defaults to
  `1/16`, and an all-state document keeps `1/16` too.
- **Cell semantics.** A voice with Note/Rest events is a timed voice with rows `0..L_v-1`
  (at least one row); an eventless state-only voice has no timed rows. `Note` starts a
  new note (absolute written pitch), `RST` starts silence, and `---` holds continuing
  state. Holds before any event are leading silence; holds after a note or rest extend it
  until the next event or the voice's end. Rows beyond a shorter voice's length are
  blank; the document height is the longest timed voice `L_v`. Writing a later row
  extends that voice to at least that row plus one. The `^` pad row marks the document
  timed height and is the next row writing can extend into. Each voice's virtual
  voice-end tail cell sits in its own command column at its voice length row: row 0 for
  an eventless voice, and row `L_v` for a timed voice (the `^` row only for the longest
  timed voice). That cell holds state commands after the final event (or all commands of
  an eventless voice, in entry order); editing it edits the tail, and a shorter voice
  shows blank cells beyond its own tail row. Writing a later row extends a timed voice
  and moves a non-empty tail into the command cell at its old end row. Writing a first
  Note/Rest at row `r` on an eventless voice creates leading holds `0..r-1` and moves
  existing tail commands into row 0's command cell. Writing Hold on an eventless voice is
  a no-op.
- **Grid navigation and notes.** With the grid focused, `Up`/`Down` move a row,
  `PageUp`/`PageDown` move ten, `Home`/`End` jump to row 0 or the pad row, and
  `Left`/`Right` move between note and command cells of every voice (moving into a voice
  selects it). Note keys `c f v g b n j m k , l .` write the one-octave palette in the SFX
  entry octave and audition it; `r`, `R` and `-` write a rest; `Space` or `Backspace`
  writes a hold. Writing a note or rest in a later row extends the voice. Grid edits
  regenerate the affected voice's canonical MML immediately in the text pane, so the grid
  and exported MML stay identical. Ctrl+1..4 selects a voice in either focus; the selected
  voice's text is shown in the pane. F7 appends an empty voice (refused at 4 with `SFX
  supports at most 4 voices`) and selects it; F8 removes the selected voice when more
  than one remains (refused at 1 with `SFX must keep at least 1 voice`) and selects the
  nearest remaining. Both are undoable without a prompt.
- **Entry octave and audition.** The SFX entry octave is SFX-local over Pyxel's full
  `O-1..O9`, starts/resets at `O4` on entering SFX, New, Open and Close, is shown as `oct
  <n>` in the header, and is adjusted by `Alt+Left`/`Alt+Right` or the strip's `<<`/`>>`
  arrows while SFX is active. Note entry and strip clicks audition through Pyxel's tone
  bank with the selected voice's effective `@` index and defaults `V100`/`Q80`, never the
  song library: when grid-synced, the last `@` at or before the cursor row (including that
  row's command before its note); when stale/text, the last `@` before the first Note
  event; `0` when note-less or invalid. The five-octave piano strip stays live: clicks
  audition their displayed pitch, its input band lights when the SFX entry octave lies in
  its displayed `C0..B4` range, and playback markers map sounding SFX voices (written
  pitch plus any `K` transpose) inside the displayed range. Stale/text playback shows no
  strip markers.
- **Command cells.** Each voice/row has a free-text Pyxel state-command cell. Enter on a
  command cell opens the command overlay when the grid is synced; a stale grid shows
  `Convert to grid first (Ctrl+G)`, and typing on a command cell shows `Press Enter to
  edit command`. Accepted state commands are `@`, `V`, `Q`, `O`, `<`, `>`, `K`, `Y` and the
  `@ENV`/`@VIB`/`@GLI` select and `{...}` definition forms; notes, rests, repeats and `L`
  timing defaults are rejected (`notes are not allowed in a command cell`, `rests are not
  allowed in a command cell`, `repeats are not allowed in a command cell`, `L timing
  defaults are not allowed in a command cell`). Snippets are validated before commit; an
  invalid commit keeps the overlay open with the error and restores the previous value.
  `Enter` commits, `Esc` cancels; typing/`Backspace`/`Delete`/`Left`/`Right`/`Home`/`End`
  edit, long snippets wrap and scroll in the overlay, and paste inserts with line breaks
  turned into spaces. Ctrl/Alt shortcuts are ignored while the overlay is open. Commands
  execute at the row start before that row's note/rest: in silence they split rests as
  needed; on a hold row while a note sounds they re-articulate that pitch starting at
  that row with the new state (converted source MML never creates such retriggers because
  source commands occur between events).
- **Tempo.** The shared **start tempo** is derived per content (non-empty) voice from the
  last `T` before its first Note/Rest event, or the last `T` anywhere in an eventless
  state-only voice, default `120`; empty voices are ignored. The header shows the shared
  tempo when content voices agree, `mixed` when they disagree, or `-` when invalid (empty
  voices never cause `mixed`). The status BPM shows the effective tempo at the cursor or
  playback row when grid-synced (including later single-voice `T` rows), otherwise the
  shared start tempo, `mixed` or `-`. `Ctrl+B` or a header click opens the `SFX tempo`
  prompt: the value must be a whole integer of at least 1 BPM (bad input says `tempo must
  be an integer of at least 1 BPM`), all texts are validated first, and on success every
  content voice's leading `T` is rewritten (a single `T<bpm>` at the start; when all
  voices are empty, `T<bpm>` is written into voice 1) as one undoable edit shown as `BPM
  <n>`. With one voice, a `T` committed on row 0 normalizes into the shared start tempo
  instead of duplicating the leading `T`, while later single-voice `T` commands stay in
  their row command cells and drive the timing plan. With two to four voices, all voices
  share the start tempo emitted at the start of every voice's MML, per-channel or
  mid-stream `T` cells are rejected (`tempo T is not allowed in this command cell`), and
  multi-voice MML with differing start tempos (`start tempo T<n> differs from voice <k>
  T<m>`) or post-event tempo changes (`post-event tempo cannot be converted with multiple
  voices`) is refused by Convert to grid while remaining valid, playable and exportable in
  text mode.
- **Trim.** `Ctrl+T` shortens the selected timed voice's length to the grid cursor row
  plus one, discarding cells and row commands beyond the cut while keeping the end tail;
  it never lengthens. Success shows `Trimmed`; an eventless voice or a cursor row at or
  beyond the voice end is a no-op showing `Nothing to trim`; a stale grid shows `Convert to
  grid first (Ctrl+G)`.
- **Command overlay input.** The command overlay captures every key until `Enter`
  commits or `Esc` cancels (Ctrl/Alt shortcuts are ignored).

#### Playback

`F5` (or `Enter` on a grid note cell) plays or stops the active SFX. The mode depends on
whether the grid is in sync:

- **Grid-synced playback** (grid in sync after Convert, or a new empty document with
  edits): validates all texts and refuses `nothing to play` when no voice contains a Note.
  Timed voices are packed from transport channel 0, eventless state-only voices are
  skipped for audio, and every shorter timed voice is padded with exact trailing rests to
  the document timed height so all channels have the same finite loop length and never
  loop early. Playback starts at the cursor row's offset (row 0 plays the whole SFX) and
  reports elapsed seconds mapped through the timing plan to the grid row; the playhead row
  is highlighted in the grid and shown as `row <r>/<total>` in the status line (BPM shows
  the effective tempo at that row, including later single-voice tempo changes). Pyxel's
  native loop restarts at row 0 after the cursor-started pass.
- **Stale/text playback** (opened before Convert, after manual text edits, or valid MML
  that cannot be represented as a grid): validates all texts and sends every non-empty
  voice string unpadded from the start, with no cursor-row offset, no row highlight, no
  strip markers and no row totals in the status (`playing`/`stopped` plus `stale`). It
  supports indefinite repeats (Pyxel loops them internally), divergent tempos and
  unrepresentable MML. The audio total is the longest finite per-voice duration when every
  included voice is finite, or unbounded when any voice has an indefinite repeat; looped
  finite and unbounded playback stay active until stopped, while finite unlooped playback
  ends at its total. Pure silent fallback stays active until stopped for infinite or
  looped finite text and stops at total for finite unlooped text.

`F6` toggles looping at runtime only (never saved; reset off on New/Open/Close). In
grid-synced playback it takes effect at the next pass boundary. In stale/text playback
while playing, `F6` stops and restarts the raw voices from the start with the new loop
flag (indefinite-repeat voices ignore the loop flag and stay active until stopped). Any
edit, undo/redo, New, Open/load, Convert to grid invocation, active rename/delete, Close
or quit stops playback; a new play start also silences any sounding audition. Invalid MML
refuses Play with Pyxel's exact error.

#### Export

`Ctrl+E` exports the active SFX's Pyxel MML voices as individual `.mml` assets:

1. Validate every voice with Pyxel's parser (invalid MML shows the exact error).
2. If no voice contains a Note command (empty, rest-only or state-only), refuse with
   `nothing to export` before any name prompt or file write.
3. If the SFX is untitled, prompt `Save SFX as` first (Save/Save As is required); Cancel
   writes nothing.
4. Create `export/sfx/<name>/` and atomically write each non-empty voice string to
   `voice-<index>.mml` using 0-based voice indices (`voice-0.mml` for voice 1, ...), plain
   UTF-8 with no extra newline added. Empty voices are skipped.
5. After all writes succeed, remove stale `voice-<n>.mml` files in that SFX's export
   folder that are not part of the current output; other files are untouched. The status
   line reports `Exported <paths>` or the error (`exporting ...`, `removing stale ...`,
   `cannot create ...`).

The existing `export/music.json` song export is unchanged and stays music-only; SFX
export never touches it.

#### Undo, dirty state and file lifecycle

One unified SFX snapshot history backs `Ctrl+Z`/`Ctrl+Y` from either focus: text edits,
grid cell edits, command-cell and tail commits, tempo edits, voice add/remove and trims
are all undoable. Consecutive plain typing/deletion runs coalesce into one step; paste,
newline, structural edits, focus/voice switches and grid/menu actions close the typing
group. Grid mutations and their regenerated MML are one atomic snapshot. Undo/redo stop
playback; undo restores clean state only when a filename is bound and the restored content
equals the saved marker (so untitled documents and an active file deleted from disk stay
dirty even if undone to their content). Save keeps history and moves the saved marker;
Save As rebinds the name and marks the new snapshot saved; New/Open reset history.
Deleting the active saved file removes the file, clears the name binding and saved marker,
keeps the content as an untitled dirty editor, and refreshes the Files list. Renaming the
active saved file moves the file, rebinds the name and refreshes the Files list
(`Renamed SFX <old> to <new>`); `F2` on an untitled SFX shows `save first`.

New and opening a selected file guard a dirty active SFX with Save / Discard / Cancel;
Cancel stays on the originating tab (Files when opened from Files, the SFX tab for
`Ctrl+N`/`Ctrl+W`/`Ctrl+Q`) and leaves the document untouched. Closing (`Ctrl+W`) guards a
dirty SFX and then returns to fresh music state; quitting (`Ctrl+Q`) guards it and exits.
Loading a file reports `Loaded <name>`; deleting reports `Deleted SFX <name>`; a rename
onto an existing name refuses inline with `an SFX named <name> already exists`.

#### Disabled music and API behavior

While an SFX document is active there is no song in memory: only SFX and Files stay
enabled. Every other music page (Configs, Song, Library, Export, Chat), music transport
and music shortcuts, template operations and API song file operations are disabled or
blocked with `Close SFX to return to music` (tab clicks and blocked keys), and no song is
installed behind the editor. Files remains reachable to open or create a song (dirty-SFX
guard first), manage saved files and show the active SFX status. The localhost HTTP API
keeps serving its static reference data, but every song/app operation is rejected
uniformly with HTTP 404 and the JSON envelope:

```json
{"ok": false, "error": {"code": "not_found", "message": "not found: no song active (SFX mode)"}}
```

The rejected operation mutates nothing (no song installed, SFX state and settings
untouched, no file written). The SFX HTTP API itself is not part of this feature; SFX
operations live in the UI-independent SFX service seam so a later API can wrap them.
After SFX closes and fresh music state is restored, the API works again.

### Chat

On Windows (the Chat tab is hidden on other platforms), the Chat tab lets you ask the
headless `omp` agent to work on the open song. Each message starts one run —
`omp -p --mode json --approval-mode yolo --append-system-prompt <file>` in the app's
working directory, stdin closed, no console window. Session resume is on by default:
while the song's session is enabled (see Session id below), the run passes
`--session-id <uuid>` instead of `--no-session`, so the first message creates the omp
session under that id and later messages — including after app restarts and song
reopenings — resume it. The history sidecar below is still read first by every run and
remains the app's readable record, with the resumed omp context as additional
continuity. The app adds no model or thinking selector and imposes no time or cost
cap of its own (an omp-side cost limit can still stop a run; see Errors). omp never
edits the
gzip-compressed song files directly: it works through the app's localhost operation API
(below), so its changes land on the live document exactly like manual edits — same dirty
flag and undo semantics — and nothing reaches disk until a save operation runs.

Chat is enabled only while the open song has a saved file. While it has none, the tab
shows `Chat is disabled: save the song first.` and sending does nothing; saving a new
song enables Chat at once, and a saved-but-dirty song stays enabled. Opening, creating
or deleting the open song rebinds or disables Chat, and reopening a song restores that
song's conversation (including its session id and disabled flag).

#### Session id and resume

The Chat header shows `Session id: <uuid>` directly beneath the title, holding this
song conversation's omp session id. The app generates and populates a fresh lowercase
UUID (v4 layout) for each song conversation automatically; switching songs switches
the value with the conversation. The box is editable, but edits are drafts only and
are never written to the sidecar until committed (by a successful send or by `Ctrl+R`
below), so partial or invalid text cannot corrupt the stored id.

- **Empty box:** clear all the text and send, and the app generates a fresh lowercase
  UUID, fills the box with it, persists it with that run's history, and uses it for
  that run — a new session.
- **Validation:** non-empty box text is trimmed and ASCII-lowercased, then must be a
  canonical lowercase `8-4-4-4-12` hex UUID — format only, with no version/variant
  nibble enforcement, so a pasted omp id with non-v4 nibbles is accepted. An invalid
  id refuses the send with an Error line in the transcript, keeps the invalid text in
  the box for editing, starts no run, and never falls back to `--no-session` or to the
  previously stored id. A valid edited id resumes the existing omp session under that
  id when omp has it, or starts one under it when it does not.
- **`Ctrl+R` (disabled toggle):** a Chat-only shortcut, working from any Chat focus,
  that toggles this song's disabled state. Disabled runs pass `--no-session`
  (stateless: no omp session is saved or resumed), the box renders dimmed with a
  `(disabled — no session)` hint, and the stored id is preserved, so re-enabling
  resumes that same session. On toggle, a valid non-empty draft is trimmed,
  ASCII-lowercased and committed (the box then shows the normalized id); an empty or
  invalid draft is abandoned and the box is restored to the stored id. A disabled
  send ignores the box draft entirely — no validation, generation or commit — and
  the stored id stays unchanged. `Ctrl+R` and box edits are inert while a run is in
  flight (focus may still enter the box) and while the song is unsaved; an unsaved
  song's box shows a fresh UUID dimmed and inert.
- **Persistence timing:** opening Chat or visiting a song never creates a sidecar by
  itself. With no sidecar file, the generated id and disabled state stay in memory
  only until the first history save, which writes both fields with the entries. With
  a non-malformed sidecar, committed session changes (a successful send, a `Ctrl+R`
  commit/toggle) persist immediately through the same atomic write as history.
  Clear chat instead removes the sidecar, and its fresh enabled state stays in
  memory until the next send. A malformed sidecar suppresses those writes (see
  History sidecar).

#### Setup: omp and the bgmrat-api skill

- Install omp. The tab header shows the detected version, or why omp could not be
  found. Discovery order: the `BGMRAT_OMP_BIN` environment variable (point it at the
  real `omp.exe`), then `%LOCALAPPDATA%\omp\omp.exe`, then a directly spawnable
  `omp.exe` on `PATH`. A `.cmd`/`.bat` shim cannot be spawned headless here and is
  refused with a message naming `BGMRAT_OMP_BIN`. The header warns when the detected
  omp is older than 19.4.1 (update recommended).
- Copy the `bgmrat-api` skill into the song workspace before chatting. Copy
  `assets/omp-skills/bgmrat-api/SKILL.md` from the repository to
  `.omp/skills/bgmrat-api/SKILL.md` inside the working directory you run `bgmrat` from
  (normally beside the EXE; if you launch the app from elsewhere, copy it there too).
  The app never copies it for you. While it is missing, the tab shows a warning with
  the copy instruction and refuses to send (your input text is kept).

#### Keys

The Chat tab opens in **Neutral** focus; it never grabs the input automatically, so
`?` and bare `[` / `]` keep their shell meanings on arrival. `Tab` cycles focus
Neutral → Input → Session id → Transcript → Neutral and `Shift+Tab` / `BackTab`
reverses. Clicking the input row focuses the input, clicking the Session id box
focuses it, and clicking the transcript area focuses the transcript.

- **Neutral focused (entry):** `?` opens help and bare `[` / `]` switch tabs;
  printable keys and `Enter` are inert. `Tab` enters the input (`Shift+Tab` /
  `BackTab` goes to the transcript). `Esc` stops a running omp, and `PageUp` /
  `PageDown` scroll the transcript.
- **Input focused:** printable characters type, including `?`, `[` and `]` (they do not
  open help or switch tabs from here). `Backspace` / `Delete` erase, `Left` / `Right` /
  `Home` / `End` move in the text. `Enter` sends: a blank prompt is ignored, a prompt
  over 4000 characters is refused with a message, and your text survives every refusal.
  `Tab` moves focus to the Session id box. `Esc` stops a running omp (the input text
  is kept, focus stays), or, when no run is active, moves focus to the transcript.
  `PageUp` / `PageDown` scroll the transcript.
- **Session id focused:** while resume is enabled, the same printable and text-field
  editing keys as the input edit the draft id; while disabled, running or unsaved
  those edits are inert. `Enter` is ignored here — sending requires Input focus. `Tab`
  moves focus to the transcript. `Esc` stops a running omp without moving focus, or,
  when idle, returns focus to the input. `PageUp` / `PageDown` scroll the transcript,
  as they do from the other focuses; mouse-wheel scrolling stays transcript scrolling.
- **Transcript focused:** `Tab` moves focus to Neutral (then `Neutral → Input`).
  `Esc` stops a running omp. `PageUp` / `PageDown` and mouse-wheel scrolling move
  through the transcript. `?`, `[` and `]` keep their normal shell meanings (help, tab
  switching).
- `Ctrl+R` toggles the per-song disabled (stateless) session state from any Chat
  focus (see Session id above); it is inert while a run is active or the song is
  unsaved.
- `Ctrl+Shift+X` clears the chat from any focus, except while a run is active (then
  it is ignored), and resets the session to enabled with a fresh UUID. When a
  history sidecar file exists — a malformed one included — a confirmation comes
  first; with no file the conversation resets at once.
- `Ctrl+Q`, `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N`, `Ctrl+Z` / `Ctrl+Y` and `Alt+Left` /
  `Alt+Right` stay global even while the input is focused.

Only one run is active at a time; `Enter` while one is active is refused, and the header
shows the running elapsed time. The transcript renders prompts, operation summaries,
assistant replies, dimmed thinking, tool activity, errors and a final usage/cost line as
plain wrapped text (there is no markdown rendering); live thinking and tool activity
appear while the run streams but are never written to history. You can keep editing by
hand during a run — manual edits and undo continue normally and add no history entries.
Changing the active song (open, new, Save As onto an existing song, renaming or deleting
the open song) stops the run; Save As onto a brand-new name carries the conversation
instead and does not stop the run. Quitting the app kills any running omp.

#### Run errors

Every failure surfaces inside the Chat tab (operation failures also appear on the
status line as usual):

- omp missing, an unspawnable `.cmd`/`.bat` shim, or a version the probe cannot read:
  the header says why, naming `BGMRAT_OMP_BIN` where that is the fix.
- The `bgmrat-api` skill missing, or the sidecar malformed: sending is refused as
  described above.
- The localhost API failing to start: reported once in the tab, and sends are refused
  until an endpoint is live.
- A run that fails to spawn, exits non-zero, or is killed: the tab shows the reason;
  `stderr` stays hidden while running and only its tail is shown on failure. Exit 3
  means omp's cost limit was reached (raise it in your omp configuration, or start a
  new chat); failures that look like credential problems get a hint to check your
  omp/provider login and API keys.

#### History sidecar

Each saved song can have a plain-JSON history file beside it, `<stem>.bgmrat-chat`
(schema version 1: entries with kind `prompt` / `operation` / `reply`, a `text` or
`summary` payload, and an ISO-8601 UTC timestamp, plus two optional top-level fields,
`omp_session_id` and `session_disabled`, storing the session state above). A missing
`omp_session_id` loads as a fresh UUID in memory and a missing `session_disabled`
means enabled; unknown extra top-level fields are ignored within version 1. A missing
file means a fresh conversation. The app is its only writer (omp only reads it) and
writes it atomically through a temporary file and rename, so a crash cannot truncate
history. The app appends your prompt when you send, one app-generated summary per API
document, file or
export mutation executed during the active run, and one reply per assistant message
with non-empty text. Read operations, transport start/stop and settings changes, manual
edits and undo never add entries.

- Renaming a song moves its sidecar with it (session id and disabled flag included);
  renaming the open song keeps the same conversation under the new name.
- Deleting a song removes its sidecar. Deleting the open song clears its file binding
  (the document stays open untitled) and disables Chat.
- Save As onto a brand-new name carries the live conversation to the new file: the
  transcript and history, the session id and disabled state, and any unsent prompt-input
  or session-id box drafts are kept, the history sidecar moves from the old name (so
  reopening the original song starts fresh while the original song file itself stays),
  and an active agent run continues without interruption. Save As onto an existing song
  file instead stops any active run, resets the target's sidecar, and binds a fresh,
  enabled, empty conversation (the operation summary still records to the previous
  song). A malformed source sidecar is not carried: its bytes stay preserved under the
  original name and the new song binds fresh and enabled. A plain save under the bound
  name keeps the conversation, its session state and any box draft.
- A malformed sidecar (anything that does not match the schema — including a present
  `omp_session_id` that is not a canonical lowercase UUID or a non-boolean
  `session_disabled`) is reported in the tab, blocks sending, and keeps its bytes
  untouched until Clear chat (`Ctrl+Shift+X`, with confirmation) resets it. It is
  never silently overwritten. A malformed load shows a fresh UUID with resume enabled
  in memory: the box stays editable and `Ctrl+R` still toggles, but those changes are
  memory-only — persistence is suppressed and the file's bytes stay untouched until
  Clear chat resets the conversation (and the session, to enabled with a fresh UUID).

#### Localhost API

The API starts lazily on the first Chat activation and stops on quit. It binds
`127.0.0.1` on an ephemeral port, generates a fresh self-signed certificate (SANs
`localhost` and `127.0.0.1`) and a random bearer token on every launch, and serves
`POST /op/<operation>` with one request per connection. Success answers
`{"ok": true, "result": {...}}`; failure answers
`{"ok": false, "error": {"code": "...", "message": "..."}}` with an HTTP status such as
400 `validation_failed`, 401 `unauthorized`, 403 `forbidden` (Host/Origin guard
rejection, or an operation-level refusal), 404 `unknown_operation` / `not_found`, 405
`method_not_allowed`, 409 `confirmation_needed`, 413 `payload_too_large` (bodies are
capped at 1 MiB), 431 `headers_too_large` or 500 `io_error`. Requests execute one at a
time on the UI thread through the same operation
layer the UI uses; the API never opens dialogs.

Each omp run receives four environment variables (secrets travel by environment,
never in argv): `BGMRAT_API_URL` (the base URL, e.g. `https://127.0.0.1:51234`),
`BGMRAT_API_TOKEN` (the bearer token the CLI presents on every call),
`BGMRAT_API_CACERT` (the launch's certificate PEM path, which the CLI trusts) and
`BGMRAT_API_CLI` (the absolute path of the single-file Python CLI materialized for
that run; see `docs/api/README.md` for its command reference). The
per-run system addendum (passed with `--append-system-prompt <file>`) names the current
song and sidecar paths, instructs omp to
read the history first and never edit the compressed song files directly, and embeds
the generated operation reference — the authoritative list of operations, payloads and
responses for that run. The preferred way to work is the CLI — shaped reads such as
`song` / `pattern <id>` for seeing the song, and the generic passthrough for every
operation:

```sh
python "$BGMRAT_API_CLI" song
python "$BGMRAT_API_CLI" op rename_pattern '{"pattern_id": 1, "name": "Lead"}'
```

The CLI prints a result as compact JSON and failures as `code: message` on stderr
(exit 3 for `confirmation_needed`, 1 for other API rejections, 2 when the call never
reached the app). It is optional at runtime: when Python is absent (probe `python`,
then `py -3`; `python3` alone is a Store stub on Windows, never an interpreter), the
curl fallback calls the same endpoint directly:

```sh
curl --cacert "$BGMRAT_API_CACERT" \
  -H "Authorization: Bearer $BGMRAT_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data-binary '{"pattern_id": 1, "name": "Lead"}' \
  "$BGMRAT_API_URL/op/rename_pattern"
```

With curl, always pass `--cacert` (with `-k` only as a loopback fallback; the token is
the real control), and judge success by the JSON envelope, not curl's exit code.

While an SFX document is active there is no song in memory, so every song and app
operation (reads included) is rejected uniformly with HTTP 404 and the envelope
`{"ok": false, "error": {"code": "not_found", "message": "not found: no song active
(SFX mode)"}}`, mutating nothing and never installing a song. Static reference data is
still served; SFX has no HTTP API endpoints.

The operation families cover the UI's app-state actions: song files (list,
new/open/save/save-as/rename/delete), document edits (metadata, pattern pool,
arrangement, steps, timing, layout and chord spans, regen rows, song BPM, looping),
libraries (read the library, add/copy/delete/move/rename/reset items, edit presets,
tones and instruments, bass/drums/rhythms cells, chord progressions and entries),
generator (read its settings, generate song/pattern, regenerate, rebuild, commit a
transpose), playback and settings (start/stop transport, read playback, input octave),
templates (list/create/rename/delete, save from song, apply) and export. Reads return
current state (the open song document, song list, library, generator settings, playback,
settings, templates);
view-only UI state — tab focus, cursor/selection, dialogs, help — is not exposed, and
neither are tracker range copy/paste (a session clipboard) or undo/redo.
Destructive or dirty-sensitive calls require the confirm flag named in the reference
(`discard` for new/open over a dirty song, `overwrite` for save-as/rename/template
writes onto an existing file, `confirm` for deletes and for generating a song over a
non-empty pool) and otherwise answer `confirmation_needed` and change nothing.
File-name arguments are validated (no separators or traversal). API mutations never
write the song file unless a save operation is called, and an API operation that
changes the active song (open/new/save-as, renaming or deleting the open song) answers
first, then stops the run and rebinds or disables Chat for the new song.

### Tracker (overlay)

`Enter` on the Song page opens the tracker for the selected pool pattern or arrangement
slot. It is a content-area overlay with a header (pattern number and name, chord, layout,
use count, anchor and timing), a sixteen-step grid over the control block and four
lane columns, and the transport. Active lanes come first, followed by any inactive ones.
The header's timing segment is the effective timing at the cursor,
`tempo <bpm> bpm <meter> 1/<step>`, with `(song <bpm>)` after it only when the effective
speed differs from the song-default speed (the pad row resolves step 15). Timing is
per-pattern: every arrangement slot — and a pool-opened pattern — starts from the song
defaults, and a pattern's own timing overrides apply from their step onward within that
pattern only, so an earlier slot's tempo never retimes a later slot; the tracker's
one-pattern audition starts from the song defaults the same way and agrees with the
pattern's slot in song playback.

- `Esc` closes the tracker.
- `Left` / `Right` move between the control block and the four lane columns, wrapping;
  `Up` / `Down` move between steps, wrapping around the sixteen steps and the pad row.
  `Ctrl+Up` / `Ctrl+Down` jump to the bar start.
- `Enter` starts or stops the one-pattern loop. Stopping snaps the cursor to the last row
  that played.
- On a lane column, note entry: `c f v g b n j m k , l .` write the one-octave palette in
  the current input octave (from the piano strip) to the cursor lane and advance.
- On the drums lane, hex digits `1`–`F` write a drum key and preview it. On the control
  block, a hex digit previews that instrument.
- On a lane column, `Space` writes a hold and advances; on the control block it only
  advances.
- `-`, `r` or `R` writes a rest and advances.
- `Backspace` clears the cursor cell, or a step's timing on the control block — step 0
  included: there it clears all three timing fields back to inheriting the song defaults
  and advances up (wrapping to the pad row), doing nothing when they are already all
  inherited. With a range anchored it deletes the selected block instead, preserving any
  step-0 timing.
- `o` transposes the selection up and `i` transposes it down, clamped to the keyboard.
- `F8` or `Shift+S` starts or clears a range anchor.
- `Ctrl+Enter` toggles the `<<` play-start row; tracker playback loops the pattern from
  that row (never later than the cursor).
- `Ctrl+C` copies the current block, `Ctrl+V` pastes it at the cursor (refused when it would
  leave the grid or the lane columns), and `Ctrl+O` / `Ctrl+I` transpose.
- `Ctrl+R` regenerates the current pattern using its retained Regeneration-overlay form
  verbatim: an explicit retained seed is sent with `keep_seed: false`, a blank retained
  seed uses the retained `keep seed` toggle (off draws the next seed, on keeps the stored
  seed), and retained overrides and freeze always apply. With no retained form it draws the
  next seed with no overrides and empty freeze. `Ctrl+Shift+R` is unbound in the Tracker and
  ignored with no action or status. `Ctrl+E` opens that overlay for the current pattern;
  `Ctrl+B` rebuilds the accompaniment while keeping the melody.
- `Ctrl+Z` / `Ctrl+Y` undo and redo.
- `Ctrl+K` opens the chord-span editor for the current pattern (see below). Opening it is
  refused while playback runs.
- `Tab` opens the tone editor and `;` or `@` opens the params popup.
- While playback runs, note, drum and rest writes are refused; stop first.

#### Tone editor popup

`Tab` in the tracker opens the tone editor for the cursor lane's effective tone. The rows
are `name`, `wave`, `attack`, `decay`, `sustain`, `release`, `vibrato`. `Up` / `Down` move
between rows; `Left` / `Right` cycle the tone on `name`, cycle the wave on `wave`, and
adjust the numeric values elsewhere; typing edits the name; digits accumulate a number on
the numeric rows; `Backspace` erases the name or zeros/resets a value. Wave and ADSR
changes re-audition the tone. `Tab` or `Esc` closes it.

#### Params popup

`;` or `@` opens the params popup. On the control block it has four rows — speed, beat, step
and layout — and on a lane column it has three — tone, volume and gate.

- `Up` / `Down` choose a row, `Left` / `Right` adjust it, and `Backspace` clears the
  override back to inheriting the song default — on the control block that includes a
  step-0 speed, beat or step override.
- On a lane row, digits type a tone id (checked against the library) or a number for the
  volume or gate (clamped to `7` and `16`).
- Beat can only change on a bar start.
- The layout row changes the pattern's layout override and refreshes the displayed lanes.
- `Tab` switches to the tone editor; `Esc`, `Enter`, `;` or `@` closes the popup.
- The popup writes per-step overrides, never the song defaults, and one undo snapshot
  covers an editing session.

#### Chord-span editor popup

`Ctrl+K` in the tracker opens the chord-span editor for the pattern the tracker is showing;
opening it is refused, with a status message, while playback runs. The popup lists the
pattern's spans as `step <n>` plus the shared chord symbol (a pattern with no spans shows one
`no spans` row), then three source fields — `chord` (the library progression, by id and
name), `entry` (the entry within it, shown 1-based with its `bar.step` location and
chord symbol; a `repeat` entry resolves to its target's mask and base) and `step` —
over a footer hint (`w write  Del delete  Esc close · spans affect Regenerate/Rebuild
only`). The source defaults to the pattern's origin progression, or the song's generator
progression for a hand-made pattern, and the step starts at the tracker cursor (pad row:
15). The raw mask is never shown.

- `Up` / `Down` move between the span rows and the three fields, wrapping at both ends;
  `Left` / `Right` cycle the focused field (`step` wraps 0–15) and do nothing on a span
  row.
- `w` writes a span at the chosen step from the chosen progression entry
  (mask and explicit base copied), silently replacing any span already there and keeping
  the spans ascending and unique. On an empty-span pattern a write above step 0 creates
  only the step-0 span first, so a second write is needed for the mid-bar span.
- `Del` deletes the highlighted span. The step-0 span is refused while other spans exist;
  deleting the sole span returns the pattern to the empty-span state.
- `Esc` or `Tab` closes the popup. One undo snapshot covers a whole editor session, taken
  on its first mutation; opening and closing without a mutation pushes nothing and does
  not dirty the song.
- Span edits are non-destructive: they never rewrite the current steps and never touch
  playback or export — they only change what the next `Ctrl+R` (regenerate) or `Ctrl+B`
  (rebuild) reads. A non-empty span list survives both unchanged. With empty spans,
  `Ctrl+R` stores one step-0 span from the first entry of the song's generator progression,
  while `Ctrl+B` uses that fallback without storing it.
- Spans are visible without opening the popup: the tracker header lists the extra span
  locations after the first chord symbol (e.g. `chord Dm +[8,12]`, capped at the first three
  extras, with an ellipsis when there are more), and the Song page's pool table has a
  `spans` column (`-` for empty spans, `1` for a single span, otherwise the count).

### Generator (overlay)

The Generator is opened with `g` on the Song page for the whole song and with `Shift+G`
for one pattern; a Library preset's `Apply` action also opens the song form, and the pool's
`Generate` button opens the pattern form. It is a content-area form whose title names the
target, the pattern and slot counts, the bar count and the seed. The field rows and action
rows differ by target. The song form
shows, in order: `preset`, `seed`, `bars`, `share identical`, `transpose`, `keep notes`,
`chord progression`, `tempo`, `meter`, `step note`, `bass`, `bass quantize`,
`bass final bar`, `drums`, `drums final bar`, `melody tone`, `sub tone`, `lowest note`,
`density`, `use 16ths`, `default layout`, then the single action `Generate song`; it hides
`pattern chord` and `pattern entry`. The pattern form shows, in order: `preset`, `seed`,
`transpose`, `keep notes`, `pattern chord`, `pattern entry`, `tempo`, `meter`, `step note`,
`bass`, `bass quantize`, `drums`, `melody tone`, `sub tone`, `lowest note`, `density`,
`use 16ths`, `default layout`, then the actions `Generate pattern` and
`Rebuild accompaniment`; it hides `bars`, `share identical`, `bass final bar`,
`drums final bar` and `chord progression`. A preset also sets song-level values the pattern
form does not use.

- `Up` / `Down` move between rows, wrapping.
- `Left` / `Right` cycle enumerated rows and toggle booleans.
- `Enter` toggles a boolean, rerolls the seed on `seed`, commits the transpose on
  `transpose`, and runs an action row.
- `Backspace` zeroes `seed`, `bars` or a final-bar row; digits type into those typed rows
  (`bars` and the final-bar rows are clamped to 256), and typing drops the preset
  shortcut.
- `Esc` closes the overlay without generating.
- `Ctrl+G` runs the primary action row (`Generate song` on the song form, `Generate pattern`
  on the pattern form) without moving the cursor to the action row; on the song form it keeps
  the zeroed-`bars` refusal and the non-empty-pool confirmation.
- `Ctrl+R` regenerates the selected pool pattern (with `Shift`, keeps the seed) and `Ctrl+B`
  rebuilds its accompaniment. Both read the pattern's stored regen rows (see Generator
  below), not the whole-song final start bars.

`bass final bar` and `drums final bar` choose where **Generate song** starts using each
library pattern's `final` row: the bass lane uses `final` from its start bar onward, and
the drums lane uses `final` from its start bar and every fourth bar after it. `0` renders
as `never` and disables `final` for that lane, as does a start beyond the song's bar
count. The defaults (`8` and `4`) reproduce the rows used before these settings existed,
so default generation sounds unchanged. The two rows govern whole-song generation only,
and applying a preset leaves them unchanged. The one-bar actions do not consume them:
they use the pattern's stored regen rows instead. **Generate pattern** has no song-bar
context, so it records `basic` for both lanes. **Regenerate**, **Regenerate same seed**
and **Rebuild accompaniment** read the selected pattern's stored bass and drums regen
rows and carry them into the new origin, so a pattern born from a `final` bar stays
`final` and a `basic` pattern stays `basic` even when its parameter snapshot's start
bars would otherwise imply `final`. A pattern with no origin regenerates and rebuilds
as `basic`/`basic` and gains an origin recording that. Those stored rows can be changed
on the Song page with the pool focused (`b`/`B` for bass, `d`/`D` for drums); toggling
stores the choice without touching the current steps, and the next regeneration or
rebuild applies it.

`Generate song` replaces the pattern pool and arrangement. When the pool is not empty it
asks for confirmation first. On success it also makes the form the song's generator
defaults and reports `Generated song`. `Generate pattern` generates one bar from the
pattern chord and entry, inserts it after the selected pool pattern and adds an
arrangement reference, reporting `Generated pattern`. `Rebuild accompaniment` keeps the
selected pattern's melody and re-rolls the rest, reading the stored regen rows for the
bass and drums lanes while sub and reverb follow their usual rebuild behaviour.
`Generate song` stores the form's tempo, meter and step note as the song defaults and
writes no per-step timing overrides; `Generate pattern` writes a step-0 timing override
on the new pattern only when its form timing differs from the song defaults. Compilation
applies timing per-pattern (see Export): each slot starts from the song defaults, so one
pattern's overrides never retime later slots — a deliberate divergence from the Python
source's cumulative cross-slot timing, while musical lane state still carries across
slots.

Leaving the `transpose` row or pressing `Enter` on it commits the value. With `keep notes`
on, every pitched note in the target is shifted in place; the commit is refused if a note
would leave `0..59`. With `keep notes` off, the value is only staged for the next
generation.

### Regeneration (overlay)

With the pattern pool focused on the Song page, `r` or the pool's `Regenerate` action
button opens the full-screen, keyboard-only Regeneration overlay for the selected pool
pattern; with the arrangement focused, `r` or the arrangement's `Regenerate` button opens
it for the selected arrangement slot. The fixed title is
`Regeneration — pattern <id> (<name>)` for a pool target or
`Regeneration — slot <n> (<name>)` for a slot target, whose source pattern id is captured
at open. In the Tracker, `Ctrl+E` opens the same overlay for the current pattern
(`Regeneration — pattern <id> (<name>)`), prefilled from that pattern's retained settings.
The overlay owns content input while open (Song keys and tracker/generator shortcuts are
inert, and there are no mouse actions inside the overlay), with one global-key exception:
plain `Ctrl+S` toggles the seed freeze as described below instead of saving, while
`Ctrl+Shift+S` and uppercase-Control-`S` encodings keep the global save/Save As path.
`Esc` or the `Close` action row
closes it with no song side effects and restores the previous screen and selection. For a
Tracker-opened overlay, `Esc` and `Close` keep the entered values (seed, `keep seed`,
overrides and freeze) for `Ctrl+R` without regenerating — they do not reset or discard
them; Song-tab overlays start from the default form every time and never write Tracker
retained settings, so closing one discards the entered values.

Rows are a seed field and `keep seed` toggle, all twelve partial overrides with an
`unchanged` sentinel, the ten freeze toggles, and the action rows `Preview candidate`,
`Commit regeneration` and `Close`. Above the rows an aligned header labels the editable
`value` column and a read-only, dimmed `when not overridden` column. Every override row
shows in that second column the value regeneration would inherit if the field is left
unchanged, whether the row is overridden or still `unchanged`: the pattern's stored origin
params and rows when it has an origin, otherwise the song generator params with
`basic`/`basic` rows; `default layout` shows the stored pattern layout when present,
otherwise the baseline params layout. Baseline text uses the same formatting as editable
values (library id plus name, `+n`/`-n` transpose, `on`/`off`, row labels, layout text,
and `-` for a missing library id). Seed, `keep seed`, freeze and action rows leave the
baseline blank. An arrangement-slot target resolves its baseline from the slot's current
source pattern and shows blank baselines when that target is missing or stale, without
changing stale-target refusal behavior.

- `Up` / `Down` move between rows with auto-scroll; `Left` / `Right` cycle enumerated and
  optional rows backward/forward including `unchanged` and toggle boolean rows.
- `Enter` toggles boolean and freeze rows and runs the selected action row.
- On `seed`, digits `0`–`9` append decimal digits, `Backspace` removes the last digit
  (becoming blank when empty), and `Delete` clears to blank. A blank seed renders
  `(blank)` and sends no explicit seed with the `keep seed` toggle deciding next-seed
  (`off`) versus keep-current-seed (`on`). An explicit seed renders `(seed set)` on the
  disabled `keep seed` row and sends `seed: Some(value), keep_seed: false`; clearing the
  seed restores the blank-seed toggle behavior. Overflowing a `u64` shows an inline error
  and keeps the previous value; a conflicting seed/keep-seed request is never emitted.
  Plain `Ctrl+S` (Control plus lowercase `s` with no Shift) toggles the seed at the
  pattern's existing seed: the origin seed when the pattern has an origin, otherwise the
  song generator seed. A blank or different seed row (including a manually typed seed) is
  filled with that existing seed; pressing `Ctrl+S` again while the row holds it clears the
  row to blank. It works on Song-page and Tracker overlays and on pattern and
  arrangement-slot targets (using the slot's current source pattern). A filled seed behaves
  exactly like the same seed typed digit by digit: `keep seed` shows `(seed set)`,
  preview/commit send it verbatim, and stale preview/error feedback clears. While the
  Regeneration overlay is open, plain `Ctrl+S` never saves, opens Save As or dirties the
  song; other save encodings keep the global save/Save As behavior.
- Every override row starts `unchanged` and cycles the existing generator-form domains
  with `unchanged` first: `bass`, `drums`, `bass quantize`, `melody tone`, `sub tone`,
  `lowest note`, `density`, `use 16ths`, `transpose`, `default layout` (using the existing
  layout display text), `bass row` and `drums row`. Only explicitly set fields are sent as
  `Some` overrides; `Backspace`/`Delete` resets an override row to `unchanged`.
- Freeze rows `freeze melody`, `freeze bass`, `freeze sub`, `freeze drums`, `freeze
  reverb`, `freeze timing` and `freeze channel 1` through `freeze channel 4` render
  `[x]`/`[ ]`; `Enter` toggles and `Backspace`/`Delete` unselects. Selected tokens are sent
  in row order, and duplicate/alias validation errors come from the existing freeze
  resolver as inline errors that change nothing.
- `Preview candidate` runs the shared dry-run with the current form and shows a result
  block headed `Preview — seed <seed>` with `melody <n> onsets  pitches <list>`,
  `bass <n> onsets`, `sub <n> onsets`, `drums <n> onsets` and `warnings: <semicolon-joined
  or none>`. It takes no snapshot, marks nothing dirty, changes no playback and never
  replaces the retained Latest generation warnings.
- `Commit regeneration` uses the existing pattern- or arrangement-slot regeneration
  operation, keeps the overlay open, and shows `Committed — <summary>` plus the same
  candidate stat/warning lines. A successful commit takes one undo snapshot, marks the
  song dirty and applies the operation's playback-stop rules (even when the candidate
  matches the source); a validation refusal changes nothing and takes no snapshot. Pool
  selection stays on the regenerated pattern. For a slot target, a slot that uniquely
  references its pattern regenerates it in place (pool selection is left as-is); a
  shared source appends a `<name>*` clone at max id + 1 and repoints only that slot, and
  pool selection moves to the new clone. Arrangement selection stays on the committed
  slot in both cases.
- A slot target is stale when preview/commit runs after undo/redo or another document
  change removes the captured pattern or changes the slot's pattern. The overlay shows an
  inline validation error and changes nothing (no snapshot, dirty flag or playback stop). After
  a shared-slot clone commit the overlay keeps targeting that slot's new clone, so further
  previews and commits work without reopening.
- Editing any field clears the inline error and the previous preview/commit result block.

#### Retained Tracker settings

Closing a Tracker-originated overlay (`Esc` or `Close`; a commit keeps it open) stores the
current form in memory under the Tracker's pattern id: the optional explicit seed, the
keep-seed state for a blank seed, the explicitly set overrides and the freeze selection.
`Esc` keeps those values for `Ctrl+R` rather than resetting them. The preview/dry-run flag
and result are never retained. `Ctrl+E` reopens prefilled from that form, and the Tracker's
single `Ctrl+R` applies the retained form verbatim: an explicit retained seed is sent with
`keep_seed: false`, a blank retained seed uses the retained `keep seed` toggle (off draws
the next seed, on keeps the stored seed), and retained overrides and freeze always apply.
With no retained form `Ctrl+R` draws the next seed with no overrides and empty freeze;
`Ctrl+Shift+R` is unbound in the Tracker and ignored with no action or status.

Retained settings survive repeated quick regenerations, previews, commits, ordinary edits
and undo/redo while the same pattern stays open. They are discarded on `Esc` when an
undo/redo clamp or close moved the Tracker off the overlay's original pattern, and clear
on Tracker close, opening another pattern, an undo/redo clamp changing the pattern id, or
any song replacement/open/new (including the API). They are never written to the song.

The overlay is a GUI-only surface: it mutates concrete patterns through the existing
operations and persists no overrides, recipes or new fields. The song format stays version
1 and the API/CLI contract is unchanged.

### Help (overlay)

`?` opens a content-area keymap overlay listing the complete keymap in topic order:
Global, Files, Configs, Song, Library, Export, SFX, Chat, Tracker, Popups, Generator,
Regeneration, Dialogs and Mouse. The keymap flows across pages inside the overlay:
unmodified `Up` /
`Down` move between pages, clamped at the first and last page, and scrolling the wheel
over the help content pages backward / forward one page per scroll, clamped the same way.
The border title shows `Help — keymap (n/m) · ↑/↓ pages` only when there is more than one
page. `Esc` or `?`
closes it from any page. While it is open, every other key is ignored (modified arrows
included), tab and content clicks do nothing, the tabs and piano strip stay visible with
the strip live, and the page underneath receives no keys.

### Dialogs

Dialogs render inside the content area and capture all input; mouse clicks do nothing
while one is open.

- **Dirty prompt** (Save / Discard / Cancel): appears before quitting, creating a new song
  or opening another song. Focus starts on Cancel; `Left` / `Right` and `Tab` / `Shift+Tab`
  move; `Enter` confirms; `Esc` cancels. Choosing Save with no filename opens the Save As
  prompt first.
- **Confirmations** (delete a song, template or used pattern; replace the pool on Generate
  song): options are Delete / Cancel or Generate / Cancel. Focus starts on the last option;
  the same movement keys apply.
- **Text prompts** (Save As, Rename song, Rename template, Rename pattern, New
  template): printable characters insert, `Backspace` / `Delete` / `Left` / `Right` /
  `Home` / `End` edit,
  `Enter` commits and `Esc` cancels. A failed action keeps the dialog open with an inline
  error.

## Keys and mouse

These bindings apply everywhere; per-page keys are in the sections above.

| Key | Action |
| --- | --- |
| `[` / `]` | previous / next enabled tab (while SFX is active, music tabs are greyed and only SFX and Files cycle; in the SFX Text focus pane and the Chat Input/Session id fields they type) |
| `Alt+Left` / `Alt+Right` | lower / raise the input octave (in SFX mode, the SFX entry octave `O-1..O9`) |
| `?` | open help; `Esc` or `?` closes it (in SFX Text focus `?` types; in Neutral and Grid focus it opens help) |
| `Ctrl+S` | save the active song or SFX (asks for a name when it has none) |
| `Ctrl+Shift+S` | Save As of the active document |
| `Ctrl+N` | new song from the built-ins, or a new SFX in SFX mode |
| `Ctrl+Q` | quit (guards the active song or SFX) |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo the active document |
| `Ctrl+Shift+X` | clear chat history (Chat tab only; ignored while a run is active) |
| `Ctrl+R` | toggle Chat session disabled/stateless mode (Chat tab only; ignored while a run is active or the song is unsaved) |

`Ctrl+Q`, `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N` and `Ctrl+Z` / `Ctrl+Y` stay global while
music is active, even while the tracker or generator overlay is open, except plain `Ctrl+S` while the Regeneration
overlay is open toggles that overlay's seed freeze instead of saving (`Ctrl+Shift+S` and
uppercase-Control-`S` encodings still save/Save As). `Ctrl+Shift+X` and `Ctrl+R` in the table above
are the exceptions: they work on the Chat tab only (and `Ctrl+R` keeps its
regenerate meaning in the tracker/generator overlays). The Chat tab's Neutral and
Transcript focuses keep `?` and `[` / `]` as shell keys (Chat entry always starts
Neutral). While the Chat
input or Session id box is focused, printable keys
(including `?`, `[` and `]`) type into that field instead (in the Session id box,
only while resume is enabled), and those Ctrl shortcuts plus
`Alt+Left` / `Alt+Right` stay global there too (see Chat). `Up` / `Down` page through help
only while the help overlay is open; they are not global bindings, and the wheel over the
help content pages the same way. A dialog captures every key, then the
pattern-info popup, then the help overlay, then the regeneration overlay, then the tracker
or generator, and only then the active page.

While an SFX document is active, key dispatch is layered: document shortcuts act on the
SFX from either SFX or Files, the active SFX tab then applies its focus ring (Neutral,
Text, Grid), and Files keeps its own page keys. `Ctrl+Q` quits, and music tabs show
`Close SFX to return to music` without switching. On the SFX tab, unbound music shortcuts
and unbound keys show the same message; Files ignores unbound keys. `Ctrl+O` is unbound
on both SFX and Files and opens nothing. The command overlay captures its own keys (see
SFX), while the strip stays live. Hint rows follow the active tab and focus: Files shows
its own keys (also while an SFX is active), the SFX tab adapts to the current focus state,
and music pages keep their existing hints. The SFX hint row adapts to the terminal width
and focus state: at 100+ columns it names the current focus state and `Ctrl+S save`; on
narrower terminals it shows a compact form that stays whole.

The mouse registry is rebuilt every frame; the topmost target under the pointer wins. Click
tab labels, buttons (`[Label]`), list rows, pool and arrangement rows, library sub-tabs,
form rows, grid cells and action buttons. Clicking a Bass, Drums or Rhythms grid cell cycles
it; right-clicking one clears it. Wheel scrolling moves the Files and Configs selections by
three rows; over the help overlay it pages backward / forward one page at a time instead of
scrolling the list beneath; over the Chat transcript it scrolls the transcript, and clicking
the Chat input row, Session id box or transcript area focuses that surface. Dialogs
and the pattern-info popup block all mouse input, strip clicks included; the tracker,
generator, regeneration and help overlays block content and tab clicks while the piano
strip stays live. In SFX mode, clicking a greyed music tab shows `Close SFX to return to
music`, clicking the SFX header opens the shared-tempo prompt, and strip clicks audition
the displayed written pitch through the selected SFX voice's effective `@` (see SFX).

### Piano strip

The strip sits above the hint row on every screen and overlay and never scrolls. It has
three rows: range bars, sharps and white keys, for a fixed five-octave keyboard. The
persisted input octave (0–4, default 2) marks the one-octave note-entry band; `<<` and `>>`
at the strip edges, or `Alt+Left` / `Alt+Right`, shift it. The octave is saved to the
settings file. The melody bar follows the song's lowest melody note and the bass bar the
bass range; playback marks the current pitch of each pitched lane, and the tracker cursor's
note is echoed. The song title or filename is right-aligned on the sharp row, and drum
abbreviations appear on the bar row when the terminal is at least 29 rows tall.

Click a key on the sharp or white row to audition it; the clicks set the note the tone
editor re-auditions but never write a note into the song. Auditions and octave shifts
work while playback runs — the note sounds on a dedicated preview channel, so the
transport keeps playing untouched.

## Files

All files live in the app's working directory.

- **`<name>.bgmrat`** — a self-contained song: metadata, generator settings, pattern pool,
  arrangement, playback range and its entire library. The file is one gzip member of
  canonical pretty JSON plus a trailing newline; plain JSON files written before
  compression still load, and every save writes the compressed form. A bad, truncated,
  trailing-data or over-64-MiB stream is refused with a message on the status line.
- **`<name>.bgmrat-chat`** — an optional plain-JSON chat history for the song of the same
  stem (schema version 1: `prompt` / `operation` / `reply` entries with ISO-8601 UTC
  timestamps), written only by the app, atomically. A missing file means a fresh
  conversation; see Chat.
- **`<name>.bgmrat-config`** — an optional standalone library template: the same
  document container, holding only a library. Templates are created with `New`, written
  with `Save from song`, and read with `Apply to song`; they are never opened as documents.
- **`sfx/<name>.bgmrat-sfx`** — a saved SFX document: plain UTF-8 JSON with `format`
  `8bit-bgm-rat-sfx`, `version` `1` and a `voices` array of 1–4 Pyxel MML strings; see
  SFX.
- **`export/music.json`** — the music export output: plain JSON for the compiled four-channel
  song. The `export/` directory is created if needed.
- **`export/sfx/<name>/voice-<index>.mml`** — SFX MML asset exports, one plain UTF-8 MML
  string per non-empty voice with 0-based voice indices; stale `voice-<n>.mml` files in
  that folder are removed after a successful export.
- **`.bgmrat-settings`** — plain JSON application settings,
  `{"version":1,"piano_octave":<0..4>}`. It stores the piano input octave; a missing,
  unreadable or invalid file quietly falls back to the default octave.

Song and template saves validate first, then replace the target atomically through a
temporary file and rename, so a failed save leaves the previous file byte-identical. SFX
saves follow the same validate-then-atomic-write rule into `sfx/`. The Files list is a
non-recursive scan of the working directory for the `.bgmrat` extension, and the Configs
list does the same for `.bgmrat-config`.
