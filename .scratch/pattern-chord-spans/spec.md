# Pattern chord-span editor

Status: ready-for-agent

## Problem Statement

A pattern's chord spans are the stored snapshot of one bar's harmony: a first chord at
step 0 and, when the source progression changes chord mid-bar, additional spans at later
steps. They are the input to `Regenerate` and `Rebuild`, and they survive both actions.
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
never the current steps, playback or export, and regeneration continues to use the stored
spans rather than re-resolving the library.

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
4. As a composer, I want a pattern with no spans to show an empty state, so that I can
   recognise a hand-made pattern rather than misreading an editor failure.
5. As a composer, I want opening the editor refused while the transport is playing, with
   a status message, so that I cannot edit a moving target.
6. As a composer, I want `Esc` or `Tab` to close the editor without changing anything, so
   that opening it by accident is harmless.
7. As a composer, I want the chord source to default to the pattern's origin progression
   when it still exists, otherwise the song's generator progression, otherwise the first
   library progression, so that the common case needs no selection.
8. As a composer, I want to cycle the chord source through every library progression, so
   that any progression can supply a span.
9. As a composer, I want to cycle the entry within the chosen progression, so that I can
   choose the chord.
10. As a composer, I want the source to show the progression id and name, the entry
    index, its bar-and-step location, and the resolved root, so that I can verify the
    choice before writing it.
11. As a composer, I want a `repeat` entry resolved to its target entry's mask and base,
    so that selecting a repeat behaves like selecting the chord it reuses.
12. As a composer, I want the entry's explicit base copied with its mask, so that root
    and bass treatment match the library definition.
13. As a composer, I want the popup not to print the raw 12-digit mask, so that the
    editor stays readable at terminal size.
14. As a composer, I want the span step initialised from the tracker cursor, adjustable
    with `Left`/`Right` and wrapping 0–15, so that placing a span takes no typing.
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
    reopened.
20. As a composer, I want deleting the step-0 span refused while other spans exist, so
    that the first-span invariant cannot be broken from the editor.
21. As a composer, I want `Del` to remove the highlighted span without confirmation, so
    that removing an accidental span is quick.
22. As a composer, I want span edits to leave the pattern's current steps, playback and
    export untouched, so that adjusting future regeneration cannot damage the notes I
    have already written or heard.
23. As a composer, I want `Ctrl+R` and `Ctrl+B` to keep regenerating from the stored
    spans, so that an authored mid-bar change is honoured instead of being replaced by
    the library progression's current shape.
24. As a composer, I want one undo snapshot per editor session, taken on the first
    mutation, so that a single `Ctrl+Z` reverts the whole span-editing episode.
25. As a composer, I want opening and closing the editor without a mutation to leave the
    undo stack and dirty flag alone, so that inspection stays free.
26. As a composer, I want every successful mutation to set a status naming the operation
    and the pattern's arrangement use count, so that I know the blast radius of a
    shared pattern edit.
27. As a composer, I want the popup to carry one footer hint line naming the keys and
    stating that edits affect only `Regenerate`/`Rebuild`, so that the non-destructive
    semantics are discoverable without documentation.
28. As a composer, I want the tracker header to list extra span locations, so that
    mid-bar patterns are visible while arranging without opening a popup.
29. As a composer, I want the header suffix capped at three locations plus an ellipsis,
    so that a dense span list cannot crowd out the rest of the header.
30. As a composer, I want a `spans` column in the pool table showing `-` for empty, `1`
    for a single span and the numeric count otherwise, so that patterns can be compared
    at table altitude.
31. As a composer, I want Pattern Info to keep showing every span's step, root and base,
    so that the detailed provenance remains available even though the table is compact.
32. As a composer, I want the editor to still open for viewing and deleting when the
    library holds no progressions, with `Ins` disabled and a status explanation, so that
    patterns carrying spans are never stranded.
33. As a composer, I want the source fields reset on every open and the step taken from
    the cursor, so that reopening is deterministic.
34. As a composer, I want the popup sized to its content and the span list scrollable, so
    that all spans remain reachable on a short terminal.
35. As a composer, I want authored spans to survive save/load and pattern copying, so
    that the harmony I designed is stable.
36. As a composer, I want `Ctrl+K` to affect only the tracker overlay, so that the Song,
    Library, Generator and other pages keep their current bindings.
37. As a developer, I want no schema or model change, so that compiling, playback, export
    and existing song files are untouched.
38. As a developer, I want the editor to reuse the existing chord-span validation, so that
    no second validity rule can drift from the first.
39. As a developer, I want the editor to follow the tone editor's row and arrow-key
    conventions, so that tracker popups behave consistently.
40. As a composer, I want the README's tracker section to document the new editor, so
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
  `Esc`/`Tab` closes. No other page gains the binding.
- **Playback gate.** Opening is refused while the transport runs, with a status message.
  The transport is never stopped implicitly.
- **Popup contents.** A scrollable list of the pattern's spans (`step <n>` plus the
  resolved root label), followed by three editable source fields: `chord`, `entry` and
  `step`, plus one footer hint line. `Up`/`Down` move across list and fields; `Left`/`Right`
  cycle the focused value; `step` wraps 0–15 and starts at the tracker cursor; `Ins`/`Enter`
  writes or replaces; `Del` removes the highlighted span. The popup is content-sized within
  the tracker area and scrolls the highlighted span into view.
- **Chord source.** `chord` cycles the library's progressions in library order, showing id
  and name. `entry` cycles that progression's entries 1-based, showing the entry's
  absolute bar-and-step location and the resolved root. Resolving an entry follows the
  existing repeat chain and copies the resolved mask and base; the raw mask is never
  displayed. Defaults on every open are: the pattern origin's progression id when the
  library still holds it, else the song generator's progression, else the first
  progression; entry 0; step from the cursor. No source choice is remembered between
  sessions.
- **Write semantics.** A write targets the chosen step and silently replaces an existing
  span there. The editor re-sorts and keeps locations unique. With empty spans, a write
  at step 0 creates the first span; a write at a greater step first creates the step-0
  span from the chosen source and requires a second write for the mid-bar location.
  `Del` removes the highlighted span; it refuses location 0 while other spans remain and
  allows deleting the sole span, returning the pattern to the empty state.
- **Non-destructive boundary.** Mutating spans does not rewrite any lane step, does not
  auto-regenerate, does not stop or alter playback, and does not change export. It only
  changes the snapshot that the next `Regenerate` and `Rebuild` read. The stored spans
  stay authoritative: `Ctrl+R` and `Ctrl+B` are not changed to re-resolve the library
  progression, and the origin's progression id remains only provenance.
- **Undo and status.** The editor is one undo session: on the first successful mutation it
  pushes one snapshot, then every further mutation in that open session appends to the
  same undo unit. Closing and reopening starts a new session. Refused operations and
  no-op opens push nothing. Each successful mutation marks the song edited and sets a
  status naming the operation and the pattern's arrangement use count (for example
  `span 8 updated · pattern used 3x`). Edits to a shared pattern definition therefore
  affect every slot that references it, with the use count as the only warning.
- **Visibility.** The tracker header keeps the first span's root label and lists the extra
  span locations: `chord d +[8,12]`, capped at the first three locations plus an ellipsis
  (`+[4,8,12,…]`). Empty spans keep `chord -`; one span has no suffix. The Song page's pool
  table gains a seventh `spans` column after `progression`: `-` for empty, `1` for one
  span, otherwise the count. Pattern Info is unchanged and remains the detailed view.
- **Edge cases.** With no progressions in the library, the popup still opens: existing
  spans can be viewed and deleted, but `Ins` is disabled and a status explains why. When
  the stored default progression is missing, fall back as described above. Patterns with
  no origin use the song generator's progression for the default. If the tracker's
  pattern disappears (unreachable through input capture), the popup closes with no
  mutation.
- **Docs.** The README tracker section gains a `Ctrl+K` bullet describing the popup, the
  key map, the non-destructive semantics and the visibility surfaces. The help overlay is
  not extended with tracker keys.
- **No new persisted state.** The pattern origin, its seed and params stay untouched; no
  "spans hand-edited" flag is stored. The spans themselves are the only record of hand
  editing.

## Testing Decisions

- Good tests drive the seam the composer drives: synthetic key events through the app
  shell into the tracker, asserting observable state only — the pattern's spans (location,
  mask, base), the rendered tracker header, the Song page's derived pool rows, the status
  message, the song dirty flag and the undo-stack length. No new test-only module or seam
  is introduced; the existing app-level tracker tests and the direct pool-row derivation
  tests are the two seams, and the popup internals may be read directly from in-crate
  tests as the existing tone-editor tests do.
- Editor behavior at the shell seam, one test per branch:
  - opening in the tracker, spans listed with steps and roots; empty pattern shows the
    empty state;
  - refused while playing, with no popup and a status;
  - `Esc`/`Tab` without a mutation leaves spans, dirty flag and undo length unchanged;
  - default source follows origin progression, then song generator, then first
    progression; source resets on reopen; step starts at the cursor;
  - cycling progression and entry resolves roots and shows the absolute entry location;
  - a `repeat` entry writes the target's mask and base;
  - add at a free step, replace at an occupied step, ascending order preserved;
  - empty pattern: first write at step > 0 creates only step 0; second write adds the
    mid-bar span;
  - delete a mid-bar span; delete step 0 refused while another exists; delete the sole
    span returns to empty;
  - one undo snapshot per session, restored by `Ctrl+Z` and reapplied by `Ctrl+Y`; reopen
    starts a fresh unit; no-op open pushes nothing;
  - each mutation sets a status containing the use count;
  - popup opens with no library progressions, `Ins` disabled, deletion still works.
- Visibility tests: header text for zero, one, two, three and more spans, including the
  ellipsis cap; direct pool-row test for the seventh column values; Pattern Info output
  unchanged.
- Preservation tests: author a span at step 8, run `Ctrl+R` and `Ctrl+B`, assert the span
  list is unchanged and regeneration did not fall back to a single library entry; save,
  reload and copy the pattern and assert the spans survive.
- Regression: trackers on patterns without spans and all existing tracker popups keep
  their bindings and behavior; the transport, compiler and export outputs are unchanged.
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
  stored spans; Pattern Info already prints every span's step, root and base; the tracker
  header already prints the first span's root and a bare `+N`; the pool table already
  prints the origin progression id and name.
- Spans are bar-relative (0–15), so any span beyond the first is by definition a mid-bar
  chord change; the header and table can safely treat "more than one" as "mid-bar".
- `Ctrl+K` is unused in production, so no binding conflict exists.
- The editor is deliberately non-destructive; a composer who wants to hear the new
  harmony must press `Ctrl+R` or `Ctrl+B` afterwards, accepting that regeneration also
  rewrites the pattern's steps.
