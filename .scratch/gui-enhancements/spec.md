Status: ready-for-agent

# GUI Surface Enhancements: Transport Duration, Warnings, Chord Symbols, and R9 Regeneration

## Problem Statement

The API and CLI gained several capabilities that the TUI never surfaced:

- **No estimated duration in the transport bar.** The transport status line
  shows the effective BPM, slot, and step, while the shared duration estimator
  already computes the estimated play-range duration (including timing
  overrides). The GUI user must leave the app or call an API read to see how
  long the arrangement will take.
- **Warnings are invisible in the GUI.** Generation warning results and the
  shared song analysis (pattern warnings, loop-seam warning, arrangement
  diagnostics) are produced by the Rust core but only appear through the API
  or CLI. Generating a song in the GUI ignores its warnings; an empty or
  single-pitch melody, a concentrated lane, or a looping seam is only noticed
  by inspecting grids manually.
- **Chord labels are inconsistent and lower quality.** The Library Chords
  editor still uses an old unsorted interval decoder that produces wrong or
  misleading quality labels for non-C roots (`IV Dm` style). The Tracker and
  pattern-info popup show root-only lowercase labels, while the shared sorted
  decoder already produces correct `<Note><quality>` symbols (for example
  `Am`, `Dm7`, `dim`, `aug`, `sus4`) used by the API and CLI.
- **R9 regeneration is API-only.** The core exposes full-parity regeneration
  (`regenerate_pattern` and `regenerate_arrangement_slot` with explicit seed,
  dry-run preview, partial overrides, and freeze), but the GUI only has quick
  pattern-regeneration shortcuts using melody fields. There is no way to
  regenerate an arrangement slot, preview a candidate's full lane stats before
  committing, choose overrides/freeze, or use an explicit seed from the GUI.

The GUI should gain all four surfaces while reusing the existing Rust reads
and operations as the single source of truth.

## Solution

Four additive GUI enhancements, sharing existing computation and operation
semantics:

1. **Transport duration display.** The global status/transport line shows the
   estimated play-range duration beside the existing BPM as `~m:ss` when a
   song has a valid non-empty play range, sourced from the shared duration
   estimator (including timing overrides). It is omitted when unavailable.
2. **Non-blocking warnings.** The Song tab shows inline warning markers on
   warned pattern rows and a loop-seam notice when the shared analysis reports
   one. A read-only Warnings popup (`w`) lists current live analysis warnings
   plus the latest generation result's warnings, which persist separately
   until the next warning-bearing generation or a song replacement/undo/redo.
   Post-generation status notes the warning count. Warnings never block or
   auto-fix.
3. **Shared chord labels everywhere in the GUI.** Library Chords editor rows
   and mask headers, Tracker header and span editor, and the pattern-info
   popup all render the shared sorted `<Note><quality>` chord symbol. The
   legacy unsorted decoder is deleted; no second chord-naming formula remains.
4. **Full-parity Regeneration overlay.** A full-screen overlay, opened from
   the Song tab (`r` key or Regenerate action button for the focused pool
   pattern or arrangement slot) and from the Tracker (`Ctrl+E` for the current
   pattern), exposes seed/keep-seed, optional dry-run preview, every partial
   override field (unchanged by default), freeze token toggles, candidate lane
   stats/warnings, inline validation errors, and commit through the existing
   operations. In the Tracker, the last settings entered in the overlay are
   retained in memory for the current pattern until the Tracker closes,
   switches to another pattern, or the song changes/loads, and
   `Ctrl+R`/`Ctrl+Shift+R` reuse that retained config for repeated generations.
   Generator-overlay shortcuts keep their current behavior.

In-app Help, README, and ADR 0001 are updated to describe the new GUI surface;
the API/CLI contract and docs stay unchanged.

## User Stories

1. As a GUI user, I want the transport/status line to show the estimated
   play-range duration beside BPM, so that I can see how long the arrangement
   will take without leaving the app.

2. As a GUI user, I want the displayed duration to come from the same shared
   duration estimator the API uses, including per-step timing overrides and
   the current play range, so that the GUI figure never disagrees with
   `get_song_duration`.

3. As a GUI user, I want the duration display to update after arrangement,
   play-range, tempo, or timing-override edits, so that it always describes
   the current song state.

4. As a GUI user, I want the duration omitted when there is no open song or
   the arrangement/play range is empty or invalid, so that no error or bogus
   `0:00` appears in the transport bar.

5. As a GUI user, I want the duration formatted as `~m:ss` (for example
   `~0:20` for 20.0 seconds), so that it reads naturally beside BPM and does
   not crowd the existing status fields.

6. As a GUI user, I want the existing status-line BPM, slot, step, audio, and
   transient-message behavior preserved, so that adding duration does not
   regress the transport bar.

7. As a GUI user, I want warned pattern rows in the Song tab's pattern pool to
   carry a visible inline warning marker, so that I can spot problematic
   patterns before arranging them.

8. As a GUI user, I want the Song tab to show the loop-seam warning when the
   shared analysis reports one, so that looping seam problems are visible in
   place.

9. As a GUI user, I want a read-only Warnings popup opened with `w` on the
   Song tab, so that I can read the full details of all current warnings.

10. As a GUI user, I want the Warnings popup to list every current analysis
    warning with pattern identity and message, plus the loop-seam warning, so
    that I do not have to inspect grids manually.

11. As a GUI user, I want the Warnings popup to include a separate section for
    the latest generation result's warnings, so that warnings shown at
    generation time remain inspectable after the transient status message
    expires.

12. As a GUI user, I want the latest generation warnings retained until the
    next warning-bearing generation or a song replacement/undo/redo, while
    current analysis warnings always reflect the live song state, so that
    neither section goes stale.

13. As a GUI user, I want generating a song to note the warning count in the
    status message, so that I know warnings exist even before opening the
    popup.

14. As a GUI user, I want warnings to be informational and non-blocking, with
    no modal gates or automatic fixes, so that I stay in control of editing
    and generation.

15. As a GUI user, I want warnings to use the same warning rules and messages
    as the API/analysis reads, so that GUI and API never contradict each
    other.

16. As a GUI user, I want an empty Warnings popup to show a clear no-warnings
    state, so that opening it on a clean song is not confusing.

17. As a GUI user, I want the Library Chords editor to show the shared sorted
    `<Note><quality>` symbol on entry rows and mask headers, so that all
    chord qualities decode correctly regardless of root.

18. As a GUI user, I want the Library Chords editor to drop the Roman-numeral
    prefix from labels, so that labels match the CLI/API chord symbols.

19. As a GUI user, I want Library Chords repeat and missing/invalid entry
    handling preserved while labels change, so that existing editor behavior
    is unaffected.

20. As a GUI user, I want the Tracker header and span editor to show shared
    chord symbols for spans and entry labels, so that the tracker matches the
    Library and API.

21. As a GUI user, I want the pattern-info popup's span lines to show shared
    chord symbols, so that all visible chord labels are consistent.

22. As a maintainer, I want every GUI chord label to call the shared decoder
    and the legacy unsorted decoder removed, so that no second chord-naming
    formula can drift.

23. As a GUI user, I want to open a full-parity Regeneration overlay from the
    Song tab with `r` (or a Regenerate action button) for the focused target
    — selected pool pattern or selected arrangement slot — so that both
    pattern and slot regeneration are available.

24. As a GUI user, I want `Ctrl+E` in the Tracker to open the Regeneration
    overlay for the current pattern, so that I can use full regeneration
    controls from the tracker context.

25. As a Tracker user, I want `Ctrl+R`/`Ctrl+Shift+R` to reuse the last
    settings entered in the Regeneration overlay for the current pattern, so
    that I can experiment through several generations without reopening the
    form each time.

26. As a GUI user, I want the Regeneration overlay to show its fixed target
    (pattern identity or arrangement slot/source), so that I always know what
    will change.

27. As a GUI user, I want a blank seed field to mean “no explicit seed” with
    the keep-seed toggle deciding next-seed vs keep-current behavior, and an
    explicit seed to disable/replace keep-seed until I clear the seed back to
    blank, so that seed handling is unambiguous and maps cleanly to the
    regeneration request.

28. As a GUI user, I want every override field — bass, drums, bass quantize,
    melody tone, sub tone, lowest note, density, use-16ths, transpose, layout,
    bass row, drums row — to default to "unchanged" and only explicitly set
    fields sent, so that unspecified source values are never overwritten.

29. As a GUI user, I want freeze selectable as toggles for melody, bass, sub,
    drums, reverb, timing, and channel selectors 1–4, so that full R9 freeze
    parity is available.

30. As a GUI user, I want an optional dry-run preview action that requests the
    shared preview and displays candidate lane stats and warnings, with no
    document changes, so that I can audition a candidate before committing.

31. As a GUI user, I want candidate previews to show melody onsets/pitches plus
    bass, sub, and drum onsets and warnings, so that I judge accompaniment
    shape numerically before committing.

32. As a GUI user, I want commit to use the current form configuration, keep
    the overlay open with a result block showing the committed candidate
    stats/warnings plus summary, and let me run further previews/commits, so
    that I can confirm the commit matched the preview before closing.

33. As a GUI user, I want a shared arrangement slot to clone to a new pool
    variant and repoint only that slot when committed, using the existing
    operation, so that source patterns and other slots stay untouched.

34. As a GUI user, I want a unique-reference arrangement slot to regenerate in
    place, so that the pool does not grow unnecessarily.

35. As a GUI user, I want any successful commit to take one undo snapshot,
    mark dirty, and apply playback-stop rules exactly as the existing
    operations do, even when the generated result matches the source, while
    dry-run previews and validation refusals take no snapshot and change
    nothing, so that GUI edits participate in normal undo/dirty accounting.

36. As a GUI user, I want invalid seed input, override values, and freeze
    selections to show inline validation errors without partial changes, so
    that failed attempts change nothing.

37. As a GUI user, I want `Esc` or the Close action to close the overlay
    without song/document side effects, leave the previous screen/selection
    readable, and store the current form values into the Tracker's retained
    settings when opened from the Tracker, so that closing is safe and
    iterative settings survive.

38. As a GUI user, I want the overlay form to be scrollable and keyboard
    navigable in the existing overlay style (keyboard-only content area, no
    new overlay mouse actions), so that all fields are reachable on small
    terminals.

39. As a GUI user, I want successful warning-bearing generation/regeneration
    results (Generate song, pattern regeneration, arrangement-slot
    regeneration) from either GUI or API-driven execution to replace the
    retained latest-generation section, while warning-less pattern
    generation/rebuild leaves it unchanged and dry-run previews never replace
    it, so that the section reflects the latest warning-bearing result.

40. As a maintainer, I want the GUI to reuse existing duration, analysis,
    chord-symbol, freeze-resolution, and regeneration validation helpers, so
    that the single source of truth is preserved.

41. As a maintainer, I want no song-format, API-operation, API-field, or
    CLI-contract changes, so that existing callers and files stay compatible.

42. As a maintainer, I want in-app Help, README, and ADR 0001 updated for the
    new GUI behavior, while API docs and the `bgmrat-api` skill remain
    unchanged.

43. As a Tracker user, I want the last regeneration settings (seed/keep-seed,
    explicit overrides, freeze tokens) retained in memory for the currently
    open tracker pattern until I leave that pattern/song context, so that
    repeated generations use the settings I last entered.

44. As a Tracker user, I want reopening the Regeneration overlay from the
    Tracker to be prefilled with those retained settings, so that I can tweak
    rather than re-enter them.

45. As a Tracker user, I want `Ctrl+R`/`Ctrl+Shift+R` to apply retained
    overrides and freeze; with a blank seed keep the existing next-seed vs
    keep-seed shortcut meaning, and with an explicit entered seed use that
    seed for both quick keys until I clear it, so that quick regeneration
    honors the last settings I entered.

46. As a Tracker user, I want dry-run/preview to remain an overlay action, not
    a retained quick-regenerate mode, so that `Ctrl+R` always commits a new
    generation using the retained config.

47. As a GUI user, I want Song-tab Regeneration overlays to start fresh each
    time, so that arrangement-level slot/pattern operations do not carry
    hidden state.

48. As a Tracker user, I want the retained settings to be cleared when the
    Tracker closes, another pattern opens, or the song is replaced/loaded, so
    that settings never leak to a different bar or song.

49. As a GUI user, I want selection after commit to stay on the regenerated
    pool pattern or arrangement slot, and when an arrangement slot clones to a
    new pool variant I want the new clone selected in the pool, so that the
    result I just created is easy to find.

50. As a GUI user, I want the Warnings popup and Song markers to reflect live
    analysis while latest-generation warnings follow the documented
    replace/clear lifecycle, so that warning information is never stale.

51. As a GUI user, I want the overlay's form controls, cycle/toggle/clear
    keys, and action rows to be explicit and consistent with the Generator
    overlay, so that I can set any override back to unchanged and reach every
    action from the keyboard.

## Implementation Decisions

### Common

- **Single source of truth.** All displayed values and edits flow through
  existing Rust reads/operations:
  - transport duration from the shared duration estimator / duration facts;
  - analysis warnings from the shared song-analysis operation;
  - generation warnings from the generation/regeneration operation outputs;
  - chord symbols from the shared sorted chord-symbol decoder;
  - regeneration preview/commit from the existing pattern and arrangement-slot
    regeneration operations with `overrides`/`freeze`.
- **Additive GUI only.** No song-format change, no new API operations or
  fields, no new CLI commands; API/Python contracts and docs/skill remain
  unchanged. GUI-only state (overlay open, form values, preview result,
  popup visibility, cached warning/duration results, tracker-scoped retained
  regeneration config) stays local in memory and is never persisted to the
  song.
- **Tab/screen boundary.** Tab-specific changes are the Song and Library tabs,
  plus the Tracker/Generator overlays, the new Warnings popup and Regeneration
  overlay, and Help. Songs, Configs, Export, and Chat tabs stay functionally
  unchanged apart from the global status line.
- **No duplicate math or validation.** GUI code may render and map errors but
  must not recompute duration, warning rules, chord symbols, freeze resolution,
  or override validation. Seed/keep-seed conflict validation, if needed by the
  overlay, is shared with the API parser rather than reproduced in GUI code.

### Transport duration display

- The global status/transport line adds the estimated play-range duration next
  to the existing BPM, formatted as `~m:ss` using total minutes (which may
  exceed 59; no hour field) and seconds zero-padded to two digits. Round
  `estimated_seconds` to nearest whole second with exact halves rounded up
  (e.g. 20.0 → `~0:20`, 19.5 → `~0:20`, 65.0 → `~1:05`).
- The value comes from the shared duration estimator for the open song's
  current play range (the same `SongDurationFacts` the API duration read
  reports), including per-step timing overrides.
- Omit the duration segment on any duration-measurement failure: no open song,
  empty arrangement, invalid play range, or song compile failure. Do not show
  an error or a fabricated duration.
- Existing status fields and semantics (effective BPM context, slot, step,
  audio, transient tail message) are preserved. The Song page header is not
  changed to avoid duplicating the figure.
- Refresh after any song edit that affects duration/play range/timing/tempo,
  on undo/redo restore, and on document replacement. If cached, the cache is
  invalidated through the same centralized hooks as other song-derived state
  (`mark_edited`, restore-after-undo/redo, document replacement); warnings and
  duration caches must not outlive those hooks. Playback position/selection
  changes alone do not alter the estimate.

### Warnings

- Warnings are non-blocking informational text; no modal confirmation gates,
  no automatic corrections, no warning configuration.
- On the Song tab:
  - each pattern with non-empty shared-analysis warnings gets a `!` suffix on
    its pool row label cell (for example `01!`); un-warned rows keep their
    current label;
  - when shared analysis reports a loop seam, the Song page header shows the
    line `loop seam: {warning}` (using the analysis warning text, for example
    `loop seam: same chord (Am) across loop seam`), omitted otherwise;
  - a successful Generate song with non-empty warnings sets status
    `Generated song — {n} warning(s) (w)` (singular `warning` for 1, plural
    `warnings` otherwise); with zero warnings it keeps `Generated song`.
- A read-only Warnings popup opened with `w` on the Song tab:
  - has title `Warnings`, sections `Analysis` and `Latest generation`, and
    closes with `Esc` or `w`;
  - the `Analysis` section lists pattern warnings as `pattern {name}: {message}`
    (from shared analysis, live for the current song) and a loop-seam entry as
    `loop seam: {warning}` when present;
  - the `Latest generation` section lists the retained warning strings
    verbatim, or `none` when present but empty; when both sections are empty
    the popup body shows only `No warnings` in place of the sections.
- **Latest-generation warning lifecycle.** The section is replaced by the
  warnings of the most recent successful warning-bearing operation result
  across GUI and API-driven execution: Generate song (`SongGenerated`),
  regenerate pattern (`PatternRegenerated`, from the overlay or Tracker
  shortcuts or API), and regenerate arrangement slot
  (`ArrangementSlotRegenerated`). Warning-bearing results replayed inside an
  `OperationsApplied` batch (API/operation `apply_ops`) replace the section
  through the same recording point in entry order, with the last
  warning-bearing inner result winning. A successful warning-bearing result
  with an empty warning list replaces the section with empty (`none`).
  Operations whose output carries no warnings (Generate pattern /
  `PatternGenerated`, Rebuild accompaniment / `PatternRebuilt`) leave the
  section unchanged. Dry-run preview results (`PatternRegenerationPreviewed`,
  `ArrangementSlotRegenerationPreviewed`) never replace retained generation
  warnings; their warnings are shown only in the overlay's result block.
  The section is cleared on song replacement/open/new (including API-driven
  document replacement), song close, and undo/redo. It persists across
  ordinary edits and transient-status expiry. Recording is centralized so
  GUI handlers and API-drained execution cannot diverge.
- **Clearing hooks.** Song replacement clearing is invoked from the shared
  operation-layer document replacement path as well as the UI reset-after-song-
  replaced path so API `open_song`/`new_song` cannot leave stale UI state.
  Undo/redo clears latest-generation warnings and invalidates cached derived
  state in the shared restore-after hook. Current analysis warnings always
  reflect live song state from shared analysis, with no stale cache.
- The popup is read-only and does not block editing after dismissal.

### Shared chord labels

- Every GUI chord label uses the shared sorted chord-symbol decoder:
  - Library Chords editor mask header and entry rows show the shared decodable
    `<Note><quality>` symbol; the Roman-numeral prefix is removed.
  - Tracker header span label and span-editor span/entry labels show the shared
    symbol.
  - Pattern-info popup span lines show the shared symbol.
- Symbols are the shared decoder's uppercase sharp-spelled note+quality output
  (e.g. `C`, `Am`, `Dm7`, `dim`, `aug`, `sus4`).
- Existing fallback/edge handling stays: repeated library entries keep repeat
  markers, missing/invalid entries keep their invalid/empty display, tracker
  extra-span loc suffix remains, and base information remains where currently
  shown.
- The legacy unsorted GUI chord decoder is deleted; no duplicate chord-naming
  implementation remains.

### Regeneration overlay

- **Form factor.** Full-screen overlay in the existing overlay style (content
  area, own keymap, keyboard-only, auto-scrolled like the Generator overlay),
  with a fixed target title, scrollable field list, result block, action rows,
  and inline error text.
- **Target title.** `Regeneration — pattern {pattern_id} ({name})` for a
  pattern target, or `Regeneration — slot {slot} ({name})` for an arrangement
  slot target (source/pattern name from the current song). The target is
  captured at open and stays fixed while the overlay is open; for a slot
  target the captured source pattern id must still occupy that slot. If an
  undo/redo or other document change removes the target pattern or changes the
  slot's pattern, preview/commit fails with an inline validation error and
  changes nothing.
- **Entry points and targets.**
  - Song tab `r` (or Regenerate action button): pool focus opens for the
    selected pool pattern; arrangement focus opens for the selected
    arrangement slot.
  - Tracker `Ctrl+E`: opens for the current tracker pattern, prefilled with
    that pattern's retained regeneration settings if any.
  - Tracker `Ctrl+R`/`Ctrl+Shift+R`: apply the retained regeneration config
    for the current pattern (see below); Generator overlay
    `Ctrl+R`/`Ctrl+Shift+R`/`Ctrl+B` keep their current behavior unchanged.
  - While the Regeneration overlay is open it owns all input in the content
    area: Tracker `Ctrl+R`/`Ctrl+Shift+R` and `Ctrl+E` have no effect (only
    the overlay's own action rows/keymap run regeneration or preview).
  - Song-tab overlays always start from the default form (no retained
    settings); Tracker opens prefill from that pattern's retained config.
- **Keymap (keyboard-only content area).**
  - `Up`/`Down` move between field and action rows with auto-scroll;
    `Esc` closes the overlay.
  - `Left`/`Right` cycle enumerated/optional rows backward/forward,
    including the optional rows' `unchanged` sentinel; `Enter` toggles
    boolean and freeze rows and executes the selected action row.
  - On the seed row, digits `0`–`9` append decimal digits; `Backspace`
    removes the last digit (becoming blank when empty); `Delete` clears the
    seed to blank. Overflowing `u64` input shows an inline error and leaves
    the previous value.
  - On override rows, `Backspace`/`Delete` reset the field to `unchanged`;
    on freeze rows they unselect the token.
  - Editing any field clears the inline error and the previous preview/commit
    result block; the result block then reflects only the latest preview or
    commit action.
- **Rows and action labels.** Action rows are `Preview candidate`,
  `Commit regeneration`, and `Close` (in addition to `Esc`). Override row
  labels use the existing generator-form field labels plus `bass row` and
  `drums row`; freeze rows are labeled `freeze melody`, `freeze bass`,
  `freeze sub`, `freeze drums`, `freeze reverb`, `freeze timing`, and
  `freeze channel 1` through `freeze channel 4`. Unset override values render
  as `unchanged`; blank seed renders as `(blank)`; booleans render `on`/`off`;
  freeze toggles render `[x]`/`[ ]`.
- **Seed/keep-seed.** The seed field is an optional explicit `u64`; blank
  means no explicit seed. A `keep seed` boolean row is effective only while
  the seed is blank: `off` (next seed, default) or `on` (keep current seed).
  When an explicit seed is set, the keep-seed row is inactive/disabled
  (rendered as `(seed set)`), the request sends `seed: Some(value)` with
  `keep_seed: false`, and clearing the seed returns to the blank-seed toggle
  behavior (request `seed: None, keep_seed: toggle`). The form never emits
  `seed: Some` with `keep_seed: true`; any shared seed-vs-keep-seed conflict
  rule is reused from the API parser/shared helper rather than duplicated in
  GUI code. Invalid seed input/overflow shows inline errors and changes
  nothing.
- **Overrides.** Every operation override field is available — bass, drums,
  bass quantize, melody tone, sub tone, lowest note, density, use-16ths,
  transpose, layout, bass row, drums row. Each row starts at the `unchanged`
  sentinel and cycles through the existing generator-form option domain
  (library ids, `BASS_QUANTIZE`, `LOWEST_NOTES`, `DENSITIES`, transpose
  range, tone ids, `Layout::ALL`, `RowChoice` basic/final, booleans), with
  `unchanged` first. Only rows not left at `unchanged` are sent as `Some`
  values in the request's optional override object; `unchanged` is omitted
  (`None`). Layout value text uses the existing layout display helper.
- **Freeze.** Freeze rows toggle the named lanes (`melody`, `bass`, `sub`,
  `drums`, `reverb`), `timing`, and channel selectors `1`–`4`, sent in row
  order in the existing freeze token form. Duplicate/alias resolution and
  validation are delegated to the existing operation/freeze resolver; errors
  appear inline and change nothing.
- **Preview.** The `Preview candidate` action calls the shared regeneration
  preview (dry-run) with the current form configuration and renders a result
  block headed `Preview — seed {seed}` with lines:
  `melody {melody_onsets} onsets  pitches {melody_pitches}`,
  `bass {bass_onsets} onsets`, `sub {sub_onsets} onsets`,
  `drums {drum_onsets} onsets`, and `warnings: {semicolon-joined warnings or none}`.
  It makes no document changes, takes no snapshot, marks nothing dirty, has
  no playback side effects, and does not replace retained generation
  warnings. Preview is optional before commit; the operation's returned
  candidate is the source of the numbers.
- **Commit.** The `Commit regeneration` action uses the current form
  configuration through the existing pattern or arrangement-slot regeneration
  operation (non-dry-run). The overlay stays open and its result block shows
  `Committed — {summary}` followed by the same candidate stat/warning lines
  as preview (`Candidate` stats plus `warnings: ...`). Every successful
  commit takes one undo snapshot, marks dirty, and applies playback-stop rules
  exactly as the existing operation does (even when the generated candidate
  matches the source). Validation refusal changes nothing and takes no
  snapshot. Arrangement-slot behavior (in-place for unique reference; new
  `<source name>*` clone at max id + 1 for shared source, repointing only that
  slot) is delegated to the existing operation.
- **Selection after commit.** Pool-pattern commits leave pool selection on
  that regenerated pattern; arrangement-slot commits leave arrangement
  selection on that slot and, when the result cloned a new pool variant, set
  pool selection to the new clone's pattern id (in-place slot commits leave
  pool selection as-is); Tracker-originated commits keep the Tracker on the
  same pattern id.
- **Close/cancel.** The `Close` action or `Esc` closes the overlay with no
  song/document side effects and restores the previous screen/selection.
  Closing an overlay opened from the Tracker stores the current form values
  under the overlay's original tracker pattern id only while the Tracker is
  still open on that same pattern id; if undo/redo/clamp moved the Tracker to
  another pattern id or it closed, the values are discarded rather than
  written to the new pattern. Closing a Song-tab overlay discards its form
  values. Errors never leave partial state.

### Retained Tracker regeneration settings

- **Scope.** In-memory only (never written to the song), keyed to the
  currently open tracker pattern id. Retained across repeated quick
  regenerations, previews, commits, ordinary edits, and undo/redo while the
  Tracker remains on that same pattern id.
- **Cleared** when the Tracker closes, the user opens a different pattern, an
  undo/redo `clamp_to_song` changes the tracker's pattern id, or the song is
  replaced/loaded/closed (including API-driven `open_song`/`new_song`
  document replacement). Song-tab Regeneration overlays are separate and
  always start fresh.
- **Stored values.** The last settings entered in the Tracker's Regeneration
  overlay: optional explicit seed, keep-seed state for a blank seed, the
  explicitly set override fields, and the freeze token selection. The
  dry-run/preview flag and preview result are not retained as quick-mode
  settings.
- **Update points.** Closing the overlay (`Close` action or `Esc`; remember
  commit keeps the overlay open) stores the current form values as that
  tracker pattern's retained config; reopening the Tracker overlay prefills
  from it. Opening/closing/committing through a Song-tab overlay never writes
  Tracker retained state.
- **Quick keys.** `Ctrl+R`/`Ctrl+Shift+R` apply the retained overrides and
  freeze. If an explicit seed is retained, both quick keys send
  `seed: Some(value)` with `keep_seed: false`. If the retained seed is blank,
  `Ctrl+R` sends `keep_seed: false` (next-seed behavior) and `Ctrl+Shift+R`
  sends `keep_seed: true` (keep-current-seed behavior). Quick regeneration
  commits through the existing regeneration operation; dry-run/preview is not
  retained.
- **Shared clearing hooks.** The same lifecycle hooks that clear latest-
  generation warnings on document replacement and undo/redo must clear or
  drop tracker-scoped retained state when the tracker closes or its pattern id
  changes; the tracker clamp path must drop retained state for a changed
  pattern id even when the tracker overlay remains open.

### Documentation

- Update in-app Help topics for: status duration display; Song warning markers
  and `w` Warnings popup; `r`/Regenerate buttons and Tracker `Ctrl+E` for the
  Regeneration overlay; retained Tracker settings reused by
  `Ctrl+R`/`Ctrl+Shift+R`; shared chord-symbol display.
- Update README's TUI/status/Help sections for the new surfaces.
- Revise ADR 0001's “GUI remains frozen” consequence to record that R9
  regeneration/freeze now has a GUI surface, while no format/API persistence
  change was made (still generation-time materialization, v1 format).
- Leave API docs and the `bgmrat-api` skill unchanged.

## Testing Decisions

- **Test behavior through the highest existing seam.** GUI tests drive `App`
  through the existing `ratatui` `TestBackend` render/interaction helpers
  (`draw`/`row_text`, `press`, `click`) and assert rendered text plus resulting
  App/song state (dirty flag, undo stack, arrangement/slot/pattern state,
  selection, playback state). Tests assert the pinned labels/text/keys above
  or presence/absence of those observable strings; no source-text or
  internal-helper assertions. Overlay tests are keyboard-only; mouse tests use
  existing Song action-button/click patterns where applicable.
- **Existing operation/read tests remain the semantics proof.** Shared
  duration, analysis/warnings, chord symbols, regeneration preview/commit,
  overrides, freeze, clone/rollback, and validation are already covered by
  Rust operation/API tests; add operation tests only if a new shared summary
  helper is introduced. No new API contract means Python CLI tests stay as-is
  and green.
- **Coverage to add at the GUI seam:**
  - status duration: valid arrangement shows the rounded `~m:ss` (including
    half-second rounding and total minutes over 59); empty/no song/invalid
    range/compile failure omits it; timing override changes displayed
    duration; cache invalidation after edits, undo/redo restore, and document
    replacement; existing BPM/slot/step/status assertions stay green.
  - warnings: `!` suffix on warned pool-row labels; `loop seam: ...` header
    line; `w` popup title/sections/`No warnings`; analysis warnings live and
    loop-seam entry; latest-generation replacement by `SongGenerated`/
    `PatternRegenerated`/`ArrangementSlotRegenerated` (including API-driven
    outputs), unchanged by `PatternGenerated`/`PatternRebuilt`, not replaced
    by dry-run previews; batch-replayed warning-bearing `apply_ops` results
    replace in entry order; cleared on undo/redo and UI/API song replacement;
    post-generate status warning count; warnings never block.
  - chord labels: Library Chords header/entries show shared symbols for
    non-C/7th/mixed qualities; Tracker header and span editor show shared
    symbols; pattern-info span line shows shared symbol; legacy label text
    disappears.
  - regeneration overlay: opens from Song pool/arrangement and Tracker
    `Ctrl+E`; keymap covers Up/Down, Left/Right cycle including `unchanged`,
    Enter toggle/action, seed digits/Backspace/Delete, override reset, Esc;
    override default-unchanged sends only set fields; seed blank-vs-explicit
    request mapping and overflow validation; keep-seed disabled with explicit
    seed; freeze toggles/errors; preview renders pinned candidate stat labels/
    warnings and leaves song/undo/dirty untouched; commit keeps overlay open
    with `Committed — ...` candidate/warnings result, updates pattern/slot,
    clones shared slot with selection rule, always takes one snapshot/marks
    dirty/stops playback on success, and validation refusal changes nothing;
    Close/Esc changes no song state and stores Tracker config only when
    Tracker-originated and still on the original pattern id; while the
    overlay is open Tracker quick keys/Ctrl+E are inert; stale targets
    (missing pattern or slot now holding another pattern) refuse preview/
    commit inline without changes.
  - retained Tracker settings: overlay close stores the form config for the
    current pattern; reopening prefills; `Ctrl+R`/`Ctrl+Shift+R` apply retained
    overrides/freeze with explicit-seed vs blank-seed semantics; settings
    clear when closing the Tracker, switching pattern (including undo/redo
    clamp to a different pattern), or changing/replacing the song (including
    API `open_song`/`new_song`); Song-tab overlays stay fresh; preview/dry-run
    not retained; Generator-overlay shortcuts remain unchanged.
- **Prior art:** existing shell/status render tests, effective-tempo tests,
  tracker span/song-info tests, library chords tests, generator overlay
  tests, regeneration/preview/freeze operation tests, and whole-app
  press/draw tests in the app test suite.
- **Verification:** project formatter check, full Rust test suite, and the
  unchanged Python CLI test suite after the last edit.

## Out of Scope

- API/CLI/operation contract changes, new operations or payload fields, and
  updates to `docs/api/` or the `bgmrat-api` skill.
- Song/library file-format changes; the R9 live-override map / format v2.
- New tabs, permanent warning panel, or changes to Songs/Configs/Export/Chat
  tabs beyond the global status line.
- Duration in the Song page header, or duplicate duration displays.
- Blocking warning dialogs, automatic fixes, warning suppression settings.
- Changing Generator-overlay regeneration shortcuts; Tracker shortcuts keep
  their keys and gain retained-config behavior.
- The F3 live replay extension against the shipped release and updates to the
  external findings/recommendations documents.
- GUI transport playback controls redesign, library editor redesign, or
  unrelated help/README cleanups.
- New mouse actions or wheel/click semantics inside the Regeneration overlay;
  its content area is keyboard-only like the Generator/Tracker overlays.
  Existing Song command-bar mouse buttons remain clickable.

## Further Notes

- Decision trail from grilling: single source of truth confirmed; warnings
  informational/non-blocking; duration on status line only as `~m:ss` with
  omission when unavailable; warnings as inline markers + `w` popup with
  live analysis + retained generation warnings; all GUI chord labels use the
  shared decoder; tab scope limited to Song/Library + Tracker/Generator
  overlays/popups/Help; regeneration full-parity overlay on Song + Tracker
  (`r`/buttons and `Ctrl+E`), Generator shortcuts unchanged; overlay defaults
  overrides to unchanged, freeze toggles, seed/keep-seed exclusive, optional
  preview, inline errors; Tracker retains the last-entered regeneration
  settings for the current pattern until the Tracker closes, switches
  pattern, or the song changes, and `Ctrl+R`/`Ctrl+Shift+R` reuse them
  (explicit seed honored by both; blank seed keeps existing modifier
  semantics; preview/dry-run not retained); Song-tab overlays stay fresh;
  Help/README/ADR updated while API docs/skill stay unchanged; existing GUI
  render/interaction + operation seams are the test seams.
- Reviewer-resolution decisions: overlay commit keeps the overlay open with a
  result block and Close/Esc returns; target/row/action/result labels and
  status/popup strings are pinned for testability; optional override rows have
  an explicit `unchanged` sentinel with cycle/reset keys; seed is an optional
  numeric field with clear-to-blank semantics and keep-seed is only active
  when seed is blank; latest-generation warnings come only from operations
  whose results carry warnings across GUI/API drains — including
  warning-bearing results inside `apply_ops` batches in entry order — while
  PatternGenerated/PatternRebuilt leave them and dry-run previews never
  replace them; successful commits always snapshot per existing operations
  (no no-op promise); regeneration overlay is keyboard-only and owns content-
  area input while open; overlay target is fixed at open with stale-target
  inline refusal; clearing hooks live in shared document-replacement/undo-
  restore/tracker-clamp paths; duration formatting and failure omission rules
  and cache invalidation hooks are explicit.
- Facts verified in the current codebase: the status/transport bar already
  resolves effective BPM; the shared duration estimator and analysis operation
  exist; the shared sorted chord decoder exists and is API-used while the
  legacy Library decoder is isolated; R9 operations accept `overrides` and
  `freeze` with `regenerate_pattern` and `regenerate_arrangement_slot`; the
  existing generator overlay form supplies field-editor patterns; `w`, `r`,
  and `Ctrl+E` are free in their respective GUI contexts.
