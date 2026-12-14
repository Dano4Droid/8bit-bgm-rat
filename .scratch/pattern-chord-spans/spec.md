# Pattern chord-span editor

Status: ready-for-agent

## Problem Statement

A pattern's chord spans are the stored snapshot of one bar's harmony: a first chord at
step 0 and, when the source progression changes chord mid-bar, additional spans at later
steps. They are the input to `Regenerate` and `Rebuild`; non-empty spans survive both
actions unchanged. Empty spans are the exception: `Regenerate` seeds one span at step 0
from the first entry of the song's generator progression and stores it, and `Rebuild`
generates from that same fallback but does not store it, so the pattern stays empty.
But the composer cannot author them. They exist only when `Generate song` happens to
split a bar, or when a song file is hand-edited; `Generate pattern` always writes a
single chord for the whole bar. A copied pattern can therefore be regenerated only over
the chords it already had, and there is no way to correct or design its mid-bar changes.

They are also hard to see. The tracker header shows only `+N` after the first chord root,
the pool table shows only the origin progression, and the full span list appears only in
the read-only Pattern Info popup. Nothing tells the composer which chord belongs at step
8, and nothing lets them move, replace, add or remove one.

## Solution

Add a chord-span editor to the tracker overlay, opened with `Ctrl+K` on the pattern the
tracker is showing. It lists the pattern's spans and lets the composer add, replace or
delete them, choosing each chord from the library's progressions by entry. Spans remain
the single source of truth: editing them changes only the next `Regenerate`/`Rebuild`,
never the current steps, playback or export. For a non-empty span list, regeneration
continues to use the stored spans rather than re-resolving the library. Empty spans
follow the app spec's one-span fallback instead (see **Non-destructive boundary**).

Make the spans visible without opening Pattern Info: the tracker header lists the extra
span locations (`chord d +[8,12]`), and the Song page's pool table gains a `spans` column
(`-`, `1`, or the count). Pattern Info remains the detailed view.

## User Stories

1. As a composer, I want `Ctrl+K` in the tracker to open a chord-span editor for the
   current pattern, so that I can inspect and change its harmony without leaving the
   tracker.
2. As a composer, I want the editor to list every span with its step and resolved root,
   so that mid-bar chord changes are visible at a glance.
3. As a composer, I want the first span and the extra spans to be visibly distinguished
   by step, so that I can tell where the bar changes chord.
4. As a composer, I want a pattern with no spans to show a `no spans` empty-state row,
   so that I can recognise a hand-made pattern rather than misreading an editor failure.
5. As a composer, I want opening the editor refused while the transport is playing, with
   a status message, so that I cannot edit a moving target.
6. As a composer, I want `Esc` or `Tab` to close the editor without changing anything, so
   that opening it by accident is harmless.
7. As a composer, I want the chord source to default to the pattern's origin progression
   when the pattern has an origin, otherwise the song's generator progression, so that
   the common case needs no selection.
8. As a composer, I want to cycle the chord source through every library progression, so
   that any progression can supply a span.
9. As a composer, I want to cycle the entry within the chosen progression, so that I can
   choose the chord — cycling `chord` to a progression with fewer entries clamps the
   entry to that progression's last entry, so a root always resolves.
10. As a composer, I want the source to show the progression id and name, the entry
    index displayed 1-based, its location as `bar.step` (1-based bar, 0-based step),
    and the resolved root, so that I can verify the choice before writing it.
11. As a composer, I want a `repeat` entry resolved to its target entry's mask and base,
    so that selecting a repeat behaves like selecting the chord it reuses.
12. As a composer, I want the entry's explicit base copied with its mask, so that root
    and bass treatment match the library definition.
13. As a composer, I want the popup not to print the raw 12-digit mask, so that the
    editor stays readable at terminal size.
14. As a composer, I want the span step initialised from the tracker cursor (a cursor
    on the pad row initialises it to 15), adjustable with `Left`/`Right` and wrapping
    0–15, so that placing a span takes no typing.
15. As a composer, I want `Ins` or `Enter` to add a span at the chosen step, silently
    replacing any span already at that step, so that correcting a step has no
    confirmation friction.
16. As a composer, I want spans kept ascending and unique after every write, so that the
    pattern remains valid and Info stays readable.
17. As a composer, I want the first span to exist at step 0 whenever the pattern has any
    spans, so that the editor never creates a pattern the validator rejects.
18. As a composer, I want adding to an empty-span pattern at a step greater than 0 to
    create only the step-0 span first, requiring a second `Ins` for the mid-bar span, so
    that the editor never silently invents a duplicate-chord span.
19. As a composer, I want deleting the sole remaining span to return the pattern to the
    empty hand-made state, so that a bootstrap add is reversible after the popup is
    reopened. (A following `Regenerate` re-seeds it; see story 23.)
20. As a composer, I want deleting the step-0 span refused, with a status message,
    while other spans exist, so that the first-span invariant cannot be broken from
    the editor and the refusal is never silent.
21. As a composer, I want `Del` to remove the highlighted span without confirmation, so
    that removing an accidental span is quick.
22. As a composer, I want span edits to leave the pattern's current steps, playback and
    export untouched, so that adjusting future regeneration cannot damage the notes I
    have already written or heard.
23. As a composer, I want `Ctrl+R` and `Ctrl+B` to keep regenerating from the stored
    spans when the list is non-empty, so that an authored mid-bar change is honoured
    instead of being replaced by the library progression's current shape. With empty
    spans, `Regenerate` seeds and stores one step-0 span from the generator
    progression's first entry, and `Rebuild` uses that fallback without storing it.
24. As a composer, I want one undo snapshot per editor session, taken on the first
    mutation, so that a single `Ctrl+Z` reverts the whole span-editing episode; an
    external `Ctrl+Z`/`Ctrl+Y` pressed while the editor is open closes the editor
    (see **Undo and status**).
25. As a composer, I want opening and closing the editor without a mutation to leave the
    undo stack and dirty flag alone, so that inspection stays free.
26. As a composer, I want every successful mutation to set a visible status naming the
    operation and the pattern's arrangement use count, so that I know the blast
    radius of a shared pattern edit.
27. As a composer, I want the popup to carry one footer hint line (`Ins write  Del
    delete  Esc close · spans affect Regenerate/Rebuild only`) naming the keys and
    stating the non-destructive semantics, so that they are discoverable without
    documentation.
28. As a composer, I want the tracker header to list extra span locations, so that
    mid-bar patterns are visible while arranging without opening a popup.
29. As a composer, I want the header suffix capped at the first three extra locations,
    with an ellipsis only when there are more than three extras, so that a dense span
    list cannot crowd out the rest of the header.
30. As a composer, I want a `spans` column in the pool table showing `-` for empty, `1`
    for a single span and the numeric count otherwise — visible at the minimum
    100×30 size — so that patterns can be compared at table altitude.
31. As a composer, I want Pattern Info to keep showing every span's step, root and base,
    so that the detailed provenance remains available even though the table is compact.
32. As a composer, I want the source fields reset on every open and the step taken from
    the cursor (pad row → 15), so that reopening is deterministic.
33. As a composer, I want the popup sized to its content but capped to the tracker
    content area, with the span-list viewport taking the remaining rows, so that all
    spans remain reachable on a short terminal.
34. As a composer, I want authored spans to survive save/load and pattern copying, so
    that the harmony I designed is stable.
35. As a composer, I want `Ctrl+K` to affect only the tracker overlay, so that the Song,
    Library, Generator and other pages keep their current bindings.
36. As a developer, I want no schema or model change, so that compiling, playback, export
    and existing song files are untouched.
37. As a developer, I want the editor to reuse the existing chord-span validation, so that
    no second validity rule can drift from the first.
38. As a developer, I want the editor to follow the tone editor's row and arrow-key
    conventions where they carry over to a list-plus-fields popup (wrapping
    `Up`/`Down` row movement, `Left`/`Right` adjusting the focused row, `Esc`/`Tab`
    to close), so that tracker popups behave consistently.
39. As a composer, I want the README's tracker section to document the new editor, so
    that the binding is discoverable outside the app.

## Implementation Decisions

- **No model change.** `ChordSpan` keeps its current shape: a bar-relative location, a
  12-cell mask and an optional explicit base. Empty `chord_spans` remains valid and means
  "hand-made"; one or more spans must start at location 0 with ascending unique
  locations in 0–15. The existing chord-span validation is the only validity rule; the
  editor must maintain it rather than inventing a parallel one.
- **Editor placement.** The editor is a new tracker popup, a sibling of the tone editor
  and the params popup, opened with `Ctrl+K` on the tracker's current pattern. It
  participates in the existing overlay precedence: dialogs, the pattern-info popup, the
  help overlay and the generator overlay swallow keys first; within the tracker, the
  tone editor and params popup swallow keys before `Ctrl+K` can open. `Ctrl+K` opens only;
  `Esc`/`Tab` closes. No other page gains the binding. Global `Ctrl+Z`/`Ctrl+Y` are
  handled before the tracker popup can capture them (see **Undo and status**).
- **Playback gate.** Opening is refused while the transport runs, with a status message.
  The transport is never stopped implicitly.
- **Popup contents and focus model.** A scrollable list of the pattern's spans
  (`step <n>` plus the resolved root label) sits above three editable source fields —
  `chord`, `entry`, `step` — plus one dim footer hint line (exact text in story 27,
  styled like the tone editor's footer). Focus is a single row, ordered top to bottom:
  the span rows (when any exist), then `chord`, `entry`, `step`. Initial focus is the
  first span row, or the `chord` field when the list is empty. `Up`/`Down` move focus
  one row and wrap at both ends. `Left`/`Right` cycle the focused field's value with
  wrapping (`step` wraps 0–15); on a span row `Left`/`Right` is consumed and does
  nothing (a list row has no value to cycle). The `Del` target — the highlighted span —
  is a separate, persistent list position: focusing a span row sets the highlight to
  that row, and focusing a field leaves the highlight unchanged (it starts at index 0).
  `Del` removes the highlighted span regardless of focus; `Ins`/`Enter` write from any
  focus; `Esc`/`Tab` close from any focus. An empty span list shows one dim,
  non-focusable row reading exactly `no spans` above the fields. After a successful
  write, the highlight moves to the span at the chosen step (the bootstrapped step-0
  span after a bootstrap write) and focus does not move; a same-value no-op write
  leaves highlight and focus unchanged (see **Write semantics**). After a delete, the
  highlight clamps to `min(old index, len - 1)`; if focus was on the deleted row it
  moves to the new highlighted row, or to the `chord` field when the list is now
  empty, otherwise focus is unchanged. Sizing and scrolling: the popup is sized to its
  content — width = widest popup line (the 71-char footer sets the floor), height =
  total popup lines (span rows, or the one `no spans` row, + three fields + footer) —
  and capped to the tracker content area through the existing `popup_area` helper
  (`src/ui/tracker/mod.rs:229-238`), which clamps the requested size to the area
  `draw` receives. When the cap bites, the span-list viewport is the remaining rows:
  popup height − 3 field rows − 1 footer row (no other chrome rows). The scroll
  anchor is focus, not the persistent highlight: when focus is on a span row the
  viewport scrolls minimally to keep that row in view, even if the highlight (e.g.
  just written) is off-screen; when focus is on a field the scroll offset does not
  move for the highlight, so the highlighted span may be off-screen until focus moves
  onto a span row.
  Inherited from the tone editor: wrapping `Up`/`Down` row movement, `Left`/`Right`
  adjusting the focused row, `Esc`/`Tab` to close, and a dim footer line. Not
  inherited: the tone editor's typing and digit accumulation — these fields are
  cycle-only — and its row-0 tone cycling, which has no list-row analogue here.
- **Chord source.** `chord` cycles the library's progressions in library order, showing id
  and name. `entry` cycles that progression's entries: the stored entry index is
  0-based and is displayed 1-based (displayed entry 1 is `entries[0]`, matching the
  generator overlay). Cycling `chord` to a progression with fewer entries clamps the
  stored entry to that progression's last entry — `entry = min(entry, len - 1)`,
  saturating at 0 for an empty progression, mirroring the generator overlay's clamp
  (`src/ui/generator/form/cycle.rs:46-52`) — so the displayed entry and resolved root
  always index a real entry and writes always resolve. The entry's location is
  displayed as `bar.step` — bar =
  `loc / 16 + 1` (1-based), step = `loc % 16` (0-based) — the same format the Library
  Chords page uses, such as `1.0` or `2.0`. The resolved root is also shown. Resolving
  an entry follows the existing repeat chain and copies the target's mask and base; a
  non-`repeat` entry copies its own mask and its own explicit `base` (`None` stays
  `None`). The raw mask is never displayed. Defaults on every open are: the pattern
  origin's progression when the pattern has an origin, otherwise the song generator's
  progression; stored entry 0 (displayed entry 1); step =
  `min(tracker cursor step, 15)`, so a cursor on the pad row (step 16) starts at 15.
  No source choice is remembered between sessions.
- **Write semantics.** A write targets the chosen step and silently replaces an existing
  span there. The editor re-sorts and keeps locations unique. With empty spans, a write
  at step 0 creates the first span; a write at a greater step first creates the step-0
  span from the chosen source and requires a second write for the mid-bar location.
  Writing the mask and base already stored at the chosen step is a complete no-op: no
  undo snapshot, no dirty flag, no status, and neither highlight nor focus moves (the
  same guard as the pattern rename path).
  `Del` removes the highlighted span; it refuses location 0 while other spans remain —
  setting the status `cannot delete the step-0 span`, pushing nothing and leaving the
  dirty flag alone — and allows deleting the sole span, returning the pattern to the
  empty state. `Del` with an empty list is a no-op with no status and no mutation.
- **Non-destructive boundary.** Mutating spans does not rewrite any lane step, does not
  auto-regenerate, does not stop or alter playback, and does not change export. It only
  changes the snapshot that the next `Regenerate` and `Rebuild` read. A non-empty
  stored span list stays authoritative: `Ctrl+R` and `Ctrl+B` are not changed to
  re-resolve the library progression, and the origin's progression id remains only
  provenance. Empty spans are the one exception, following the app spec: both actions
  generate from one fallback span at step 0 built from the first entry of the song's
  generator progression (a `repeat` resolves to its target), but `Regenerate` stores
  that fallback span in the regenerated pattern while `Rebuild` keeps the stored list
  empty.
- **Undo and status.** The editor is one undo session: on the first successful mutation it
  pushes one snapshot, then every further mutation in that open session appends to the
  same undo unit. Closing and reopening starts a new session with a fresh `pushed` flag.
  A same-value no-op write and a no-op open (opened and closed without a mutation)
  push nothing, set no status and do not dirty the song; `Del` on an empty list is
  likewise a no-op with no status. Two refusals are the exception: each sets its
  status and nothing else — a refused delete (step 0 while other spans remain) sets
  only `cannot delete the step-0 span`, and a refused open during playback sets only
  the playback-gate status (see **Write semantics** and story 20); neither pushes
  undo nor dirties the song. Each successful mutation first marks the song edited and
  then sets a status naming the operation, the step actually written or deleted, and
  the pattern's arrangement use count — `span <n> added · pattern used <u>x`,
  `span <n> updated · …` or `span <n> deleted · …`, where `<n>` is that step and
  `<u>` the use count — because marking edited clears any transient status, so the
  write status must be set after it to remain visible. A bootstrap write at a chosen
  step greater than 0 writes only step 0, so its status is `span 0 added · …`, naming
  step 0 rather than the chosen step. Edits to a shared pattern
  definition therefore affect every slot that references it, with the use count as the
  only warning. External undo/redo: global `Ctrl+Z`/`Ctrl+Y` are handled before the
  tracker popup, so the popup cannot capture them. Any `Ctrl+Z`/`Ctrl+Y` pressed while
  the editor is open closes the editor and then applies the restore; the editor itself
  mutates nothing on a restore, and its session `pushed` flag is discarded with the
  closed session. If the restore makes `clamp_to_song` swap the editor's pattern for
  another one — or leaves it missing, including when the undo empties the pool — the
  editor stays closed. Reopening after a restore starts a fresh session against the
  restored, clamped pattern.
- **Visibility.** The tracker header keeps the first span's root label and lists the extra
  span locations: `chord d +[8,12]`. The suffix shows the first
  `min(3, extras)` extra locations and an ellipsis only when there are more than three
  extras, where extras = span count − 1: three extras render `+[4,8,12]` with no
  ellipsis, four extras render `+[4,8,12,…]`. Empty spans keep `chord -`; one span has
  no suffix. The Song page's pool table gains a seventh `spans` column after
  `progression`: `-` for empty, `1` for one span, otherwise the count. Pool width
  budget: column widths are label 6, name 20, uses 5, layout 16, chord 5,
  progression 24, spans 6 (total 82) whenever that fits the pool pane's inner width
  `W`. Header truncation (required, owned by the visibility ticket): the headers'
  real lengths are label 5, name 4, uses 4, layout 6, chord 5, progression 11,
  spans 5, but `header_line` today only pads (`format!("{:<width$}")`,
  `src/ui/widgets/table.rs:60-69`) and never truncates, unlike `row_line`
  (`:71-77`), which clips each cell to its column width. `header_line` must clip
  each header to its column width exactly as `row_line` clips cells
  (`chars().take(width)`, then pad), so a shrunk column renders a truncated header
  (`progression` at width 6 renders `progre`) and the header line's total width
  always equals the sum of the column widths. Other tables are unaffected: every
  non-pool header already fits its column width. When `W < 82`, take the deficit
  from the columns in this order, each only as far as needed to fit and never below
  its floor — `progression` (floor 6), then `name` (floor 8), then `layout`
  (floor 9), then `label` (floor 3); never shrink `uses`, `chord` or `spans`. At
  the minimum 100-column terminal the pool pane is 48% of the width, so `W` is 46
  and the budget yields label 6, name 8, uses 5, layout 10, chord 5, progression 6,
  spans 6 — sum exactly 46, so with header truncation the header line is exactly 46
  cells, `progression` renders truncated as `progre`, and the `spans` header (5 chars
  in its 6-wide column) and its values render fully. The same order fits every
  `W` from 42 to 45 exactly (label shrinks 6→3 across `W` 45→42, its header
  truncating to `lab` at `W` 42), because the floors sum to 3+8+5+9+5+6+6 = 42.
  Below `W` 42 even the floors exceed `W`: widths stay at their floors, the line is
  wider than the pane and its right edge (`spans`) is clipped by the pane — under
  the supported minimum, so no additional rule. Shrunk columns truncate cell text,
  as `row_line` already clips every cell to its column width. Pattern Info is
  unchanged and remains the detailed view.
- **Edge cases.** There is no no-progressions or missing-default state to handle through
  the shell, and therefore no disabled-write state: a valid song always resolves its
  generator progression and every origin progression (the existing validation requires
  both), deleting a referenced progression is blocked, and applying a template
  validates the song's references against it. The only shell-reachable defaults are
  the origin progression and, for a pattern with no origin, the generator progression.
  Both `Ins` and `Enter` are always enabled wherever a progression exists to write
  from (**Chord source**'s entry clamp keeps the entry in range after cycling to a
  shorter progression, so a root always resolves). (If an implementation keeps a defensive empty-library guard anyway, it is a
  model-level path, tested directly rather than through the shell; it is not
  required.) A cursor on the tracker pad row starts the step at 15 (see **Chord
  source**). If the editor's pattern is missing, or `clamp_to_song` after a restore
  swaps it for a different pattern, the popup closes with no mutation; this is
  reachable through an external undo/redo (see **Undo and status**), not unreachable.
- **Docs.** The README tracker section gains a `Ctrl+K` bullet describing the popup, the
  key map, the non-destructive semantics and the visibility surfaces. The authoritative
  app design spec (`.scratch/8bit-bgm-rat/spec.md`) is amended where this feature changes
  it: the Song pool-columns sentence, the tracker header's `+n` sentence and the Tracker
  keymap gain the new behavior and `Ctrl+K`. The in-app help overlay is not extended with
  tracker keys.
- **No new persisted state.** The pattern origin, its seed and params stay untouched; no
  "spans hand-edited" flag is stored. The spans themselves are the only record of hand
  editing.

## Testing Decisions

- Good tests drive the seam the composer drives: synthetic key events through the app
  shell into the tracker, asserting observable state only — the pattern's spans (location,
  mask, base), the rendered tracker header, the Song page's derived pool rows, the status
  message, the song dirty flag and the undo-stack length. No new production seam is
  introduced; the existing app-level tracker tests, the direct pool-row derivation tests
  and a 100×30 render assertion are the seams, and the popup internals may be read
  directly from in-crate tests as the existing tone-editor tests do. New tests go in new
  test files registered alongside the existing modules: the editor, popup and focus
  branches in `src/ui/app/tests/tracker_spans.rs`, and the preservation and regression
  branches in `src/ui/app/tests/tracker_spans_ops.rs`; visibility tests extend the
  existing pool and table test modules. Nothing is appended to
  `src/ui/app/tests/tracker.rs` (348 lines; the new tests would breach its 600-line
  ceiling) — test organization only, no new production module or seam, and each new file
  stays within the 400-line target / 600-line test ceiling.
- Editor behavior at the shell seam, one test per branch:
  - opening in the tracker, spans listed with steps and roots and the first span row
    focused/highlighted; empty pattern shows the exact `no spans` row with the `chord`
    field focused;
  - refused while playing: start tracker playback, press `Ctrl+K`, assert no popup,
    the transport is still running, a status is set, and spans, dirty flag and undo
    length are unchanged;
  - `Esc`/`Tab` without a mutation leaves spans, dirty flag and undo length unchanged;
  - default source is the origin progression, and the generator progression for a
    pattern with no origin; source resets on reopen; step starts at the cursor;
  - pad row: with the tracker cursor on the pad row (step 16), opening shows step 15
    and one `Ins` writes a span at location 15 (on a pattern that already has step 0);
  - cycling progression and entry shows the progression id and name, the stored-0 entry
    displayed 1-based, the entry location as `bar.step` (1-based bar, 0-based step,
    e.g. loc 16 renders `2.0`), and the resolved root; cycling `chord` from an
    11-entry progression with the entry on its last (displayed 11) to a 4-entry
    progression clamps the entry to displayed 4, and the resolved root and written
    chord are that progression's last entry;
  - step wrap: step 15 `Right` → 0 and step 0 `Left` → 15;
  - a `repeat` entry writes the target's mask and base; a non-`repeat` entry writes its
    own mask and its explicit `base`, and writes `base = None` when the entry has none;
  - no raw 12-digit mask appears anywhere in the rendered popup text;
  - the footer hint line renders exactly (`Ins write  Del delete  Esc close · spans
    affect Regenerate/Rebuild only`);
  - add at a free step, replace at an occupied step (via both `Ins` and `Enter`),
    ascending order preserved; writing the mask and base already at the step is a
    complete no-op — spans, dirty flag, undo length, status, highlight and focus all
    unchanged;
  - empty pattern: first write at step > 0 creates only step 0 (and its status names
    step 0, `span 0 added · …`, not the chosen step); second write adds the mid-bar
    span;
  - focus model: `Up`/`Down` wrap from the last field back to the first span row and
    from the first span row back to `step`; `Left`/`Right` on a span row changes
    nothing; focusing a span row moves the highlight, focusing a field leaves it;
    `Del` from a field focus still deletes the highlighted span; after a write the
    highlight sits on the written span, and a same-value no-op write leaves highlight
    and focus where they were;
  - short terminal: at a 100×12 render the tracker content area is 8 rows high, so
    the popup is capped to 8 rows and the span-list viewport is the remaining 4 rows
    (after the three fields and the footer); with a span at every step (16 spans),
    moving focus down to the step-15 row renders it in view (the list scrolls to the
    focus anchor), the popup fits inside the tracker content area, and the field
    rows and footer still render;
  - delete a mid-bar span with focus on its row: focus and highlight move to the
    clamped row `min(old index, len - 1)` (asserted); delete step 0 refused while
    another exists, with the `cannot delete the step-0 span` status, no undo push
    and no dirty flag; delete the sole span returns to the empty `no spans` state
    with focus on `chord`; delete while a field is focused deletes the highlighted
    span (highlight clamped) and leaves focus on that field; `Del` on an empty
    list is a no-op;
  - steps/export untouched: snapshot the pattern's steps and the compiled export
    before and after a span write and assert both equal (playback state is not
    snapshotted here: the editor cannot open during playback — see the
    playback-gate bullet above — so asserting transport state around a write would
    prove nothing);
  - one undo snapshot per session, restored by `Ctrl+Z` and reapplied by `Ctrl+Y`; reopen
    starts a fresh unit; no-op open pushes nothing;
  - each mutation's status containing the use count is still visible afterwards (set
    after the dirty mark, which clears transient status) and naming the step actually
    written or deleted (`span 0 added` for a bootstrap write at a chosen step > 0);
  - external undo/redo while open: after a mutation in the editor, `Ctrl+Z` with the
    popup open closes the popup and reverts to the pre-session spans, and reopening
    starts a fresh session whose next mutation takes its own snapshot; `Ctrl+Y` while
    open likewise closes it; an undo that empties the pool (the editor's pattern was
    created by an undoable operation) closes the popup with its pattern missing and
    writes nothing.
- Visibility tests: header text for zero spans, one span, two extras, three extras (no
  ellipsis) and four extras (ellipsis); direct pool-row test for the seventh column
  (`-`/`1`/count); a 100×30 render assertion that the pool's `spans` header and a sample
  value are visible in the rendered buffer (not only that `pool_rows` returns seven
  cells), with the `progression` header truncated to its 6-wide column (`progre`);
  a direct table test that a header longer than its column width is truncated to
  that width, exactly as `row_line` clips cells; Pattern Info output unchanged.
- Preservation tests: author a span at step 8, run `Ctrl+R` and `Ctrl+B`, assert the
  non-empty span list is unchanged and regeneration did not fall back to a single
  library entry; delete the sole span, run `Ctrl+R`, assert exactly one span at step 0
  whose mask and base are the resolved first entry of `generator.chord`; delete the sole
  span, run `Ctrl+B` on a pattern with a melody, assert the spans stay empty; save,
  reload and copy the pattern and assert the spans survive.
- Regression: `Ctrl+K` pressed on each non-tracker page (Songs, Configs, Song, Library,
  Export, and with the Generator overlay open) opens no popup and changes nothing;
  trackers on patterns without spans and all
  existing tracker popups keep their bindings and behavior; the transport, compiler and
  export outputs are unchanged; after editor writes (bootstrap, replace, delete-to-empty)
  the song still passes the existing validation. No shell test exercises an empty
  progression library or a missing default progression: both are unreachable for a valid
  song (see **Edge cases**); a defensive guard, if kept, is tested at model level
  directly instead. Docs check (text search at the gate, not a cargo test): the README
  tracker section carries the `Ctrl+K` chord-span bullet, and the authoritative app
  spec's Song pool-columns, tracker-header and Tracker-keymap sentences match this
  feature.
- Prior art: the app-level tracker popup tests (tone editor, params) and the Song page's
  info/pool-row tests. The full gate remains `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings` and `cargo test`.

## Out of Scope

- A 12-cell role editor for arbitrary masks outside the library progressions.
- Duplicating an existing span as a source, or a "split span" action.
- Re-resolving spans from the library progression on `Ctrl+R`/`Ctrl+B`, or any change to
  regeneration, rebuilding, seeding or origin data.
- Option B: making `Generate pattern` bar-aware or emitting mid-bar spans at generation
  time.
- Adding or editing spans from the Song page, Pattern Info popup, Library Chords page or
  any other surface.
- A persisted "spans hand-edited" flag, provenance display changes, or Info becoming
  editable.
- Mouse support in the popup.
- Adding tracker keys to the `?` help overlay.
- Chord audition or preview from the popup.
- Changing chord-span validation, the song format, the compiler or export.

## Further Notes

- The repository currently has no `GLOSSARY.md` and no `docs/adr/`; vocabulary follows
  the existing main spec: pattern, chord span, progression, entry, mask, base, origin,
  pool, arrangement, regenerate, rebuild, tracker overlay, status line.
- Current behavior this feature builds on: regeneration and rebuilding already preserve
  non-empty stored spans, while empty spans use the generator-progression fallback
  described above (`Regenerate` stores it, `Rebuild` does not); Pattern Info already
  prints every span's step, root and base; the tracker
  header already prints the first span's root and a bare `+N`; the pool table already
  prints the origin progression id and name.
- Spans are bar-relative (0–15), so any span beyond the first is by definition a mid-bar
  chord change; the header and table can safely treat "more than one" as "mid-bar".
- `Ctrl+K` is unused in production, so no binding conflict exists.
- The editor is deliberately non-destructive; a composer who wants to hear the new
  harmony must press `Ctrl+R` or `Ctrl+B` afterwards, accepting that regeneration also
  rewrites the pattern's steps.
