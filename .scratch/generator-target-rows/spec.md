Status: ready-for-agent

# Target-scoped Generator rows and actions

## Problem Statement

The Generator overlay always shows every field row and every action, even though which of them
apply depends on how the form was opened. Opening the form for the whole song shows
`pattern chord` and `pattern entry`, which whole-song generation never reads. Opening it for one
pattern shows `bars`, `share identical`, `bass final bar` and `drums final bar`, none of which
one-bar generation consumes, and it shows `chord progression`, which one-bar generation does not
read either. Both forms list all three actions, so the song form offers `Generate pattern` and
`Rebuild accompaniment`, while the pattern form offers `Generate song`. Rebuild reads no form
field at all: it re-rolls the selected pool pattern's accompaniment from that pattern's stored
origin settings (or from the song generator's defaults when the pattern has no origin), using
the song's chord progression.

The composer therefore scans a long form and has to know from memory which rows and actions are
inert, and a row that looks editable but never affects the result is a silent trap. Nothing in
the overlay distinguishes "applies here" from "does not apply here".

## Solution

The Generator overlay renders only the rows and actions its target can use.

- Opened for the whole song, the form shows the whole-song rows and the single action
  `Generate song`. `pattern chord` and `pattern entry` are gone from it.
- Opened for one pattern, the form shows the pattern rows and the actions `Generate pattern` and
  `Rebuild accompaniment`. `bars`, `share identical`, `bass final bar`, `drums final bar` and
  `chord progression` are gone from it.

Hiding is automatic and derived from the target every time the form opens; there is no user
toggle, no reveal key and nothing persisted. `preset`, `seed`, `transpose`, `keep notes`, the
timing rows, the remaining bass and drums rows, the tone rows, the melody rows and
`default layout` stay visible in both targets. Because `Generate song` is no longer offered from
the pattern form and `Generate pattern` is no longer offered from the song form, each action is
reached from exactly one form: `g` on the Song page opens the song form, a Library preset's
`Apply` action also opens the song form, and the pool's `Generate` button opens the pattern form.

The Generator help topic and the README list the rows and actions for both targets, the Song
page help and README say how each form is opened, and both state that a preset also writes
song-level values the pattern form does not use. The overlay itself stays silent about the
hidden rows.

## User Stories

1. As a composer opening the Generator for the whole song, I want to see only the rows that
   whole-song generation reads, so that I do not have to work out which visible rows are inert.
2. As a composer opening the Generator for one pattern, I want to see only the rows that one-bar
   generation reads, so that the form matches what it will produce.
3. As a composer, I want the song form to stop showing `pattern chord`, so that I am not
   invited to edit a chord it ignores.
4. As a composer, I want the song form to stop showing `pattern entry`, so that I am not
   invited to pick an entry it ignores.
5. As a composer, I want the pattern form to stop showing `bars`, so that I do not type a length
   it ignores.
6. As a composer, I want the pattern form to stop showing `share identical`, so that I do not
   set a sharing policy a single bar cannot use.
7. As a composer, I want the pattern form to stop showing `bass final bar` and `drums final bar`,
   so that the two whole-song rows do not look like pattern controls.
8. As a composer, I want the pattern form to stop showing `chord progression`, so that the form
   does not show a progression the action replaces with `pattern chord`.
9. As a composer, I want `preset` to stay visible in both forms, so that I can still seed a form
   from a preset wherever I open it.
10. As a composer, I want `seed`, `transpose`, `keep notes`, the timing rows, the remaining bass
    and drums rows, the tone rows, the melody rows and `default layout` to stay visible in both
    forms, so that the rows that always apply are always there.
11. As a composer, I want the song form to offer only `Generate song`, so that the action list
    says what this form is for.
12. As a composer, I want the pattern form to offer `Generate pattern` and
    `Rebuild accompaniment`, so that both pattern actions live together.
13. As a composer, I want `Generate pattern` to be reachable from exactly one form, so that I
    never have to guess which of two paths I took.
14. As a composer, I want `Generate song` to be reachable from exactly one form, so that a form
    opened for one bar cannot replace the whole song.
15. As a composer, I want a Rebuild inside the pattern form to keep acting on the selected pool
    pattern, so that its behaviour matches the shortcut I already use.
16. As a composer, I want `Ctrl+B`, `Ctrl+R` and `Ctrl+Shift+R` to keep working while either
    form is open, so that gating the action rows does not remove shortcuts.
17. As a composer, I want the five rows hidden from the pattern form to keep their stored values,
    so that reopening the song form shows what I last set.
18. As a composer, I want a pattern generated from the pattern form to keep recording the
    provenance-only final start bars, so that stored pattern settings stay complete.
19. As a composer, I want whole-song generation to keep writing the whole generator block from
    the rows it shows, so that hidden row values are never silently dropped from the song.
20. As a composer, I want a preset to write the same fields on both forms, so that the same
    preset does not mean different things depending on where I opened the form.
21. As a composer, I want the overlay to say nothing about hidden rows, so that the form stays as
    short as the feature intends.
22. As a composer, I want the Generator help topic to list the rows and actions of both forms, so
    that I can learn the contract without opening both.
23. As a composer, I want the help topic to say the two forms differ by target, so that a shorter
    form is never mistaken for a bug.
24. As a composer, I want the Song page help and README to say that `g` and a Library preset's
    `Apply` open the song form while the pool's `Generate` button opens the pattern form, so
    that the moved action is still discoverable.
25. As a composer, I want the help to note that a preset also sets song-level values the pattern
    form does not use, so that an apparently untouched row is explained.
26. As a composer, I want `Up` and `Down` to wrap across only the visible rows, so that navigation
    never lands on something I cannot see.
27. As a composer, I want digits, `Backspace` and `Enter` to behave exactly as before on the rows
    that remain, so that the shorter list does not change any editing rule.
28. As a composer, I want hidden rows to have no key that reveals them, so that there is one row
    list per form and not two.
29. As a composer, I want opening either form to look the same as today apart from the missing
    rows, so that the change is a subtraction and not a new form design.
30. As a composer with an existing song, I want no settings, song file or library change, so that
    my documents behave exactly as before.
31. As a developer, I want the visible row list derived from the target in one place, so that the
    form and its actions cannot drift apart.
32. As a developer, I want the same row identity, cycling, typing and dispatch logic behind the
    filtered list, so that filtering cannot change per-row behaviour.
33. As a maintainer, I want the help and README to name both row sets, so that the documented
    contract matches what each form renders.

## Implementation Decisions

- **Target stays the only input.** The form's target is fixed when it opens and is the sole
  determinant of the visible row list and action list. The focused row, the entered values and
  the library contents do not influence visibility.
- **Two explicit lists, not a visibility predicate.** Each target owns a fixed field list and a
  fixed action list. There is no per-row "applicable" function, no value-conditional hiding and
  no per-row enable/disable style; a row is either in the list or not present.
- **Row identity is unchanged.** The same row identifiers, cycling, typed-digit accumulation,
  `Backspace` zeroing, transpose commit and per-row `Enter` dispatch run behind the filtered
  list. Only the list handed to navigation, confirm and render changes, and the cursor wraps on
  the visible count.
- **Actions follow the target.** `Song` offers `Generate song`; `Pattern` offers
  `Generate pattern` and `Rebuild accompaniment`. Confirm keeps dispatch for all three action
  rows; a row the target does not offer is not focusable, so its dispatch is unreachable from
  that form rather than disabled or greyed.
- **Rebuild belongs to the pattern form.** The song form loses the action row. The shortcut
  keeps working from either form and still acts on the selected pool pattern, which is the
  behaviour it has today.
- **Render is untouched apart from alignment.** The overlay already windows a row list and clamps
  its scroll offset to the cursor; a shorter list simply scrolls less. The error line's slot, the
  selected-row style and the fixed-size bordered block are unchanged. The parallel value list
  must be built from the visible field rows, not the full field list: a row's rendered value is
  looked up by the row's position in the visible list, so leaving that list unfiltered shifts
  every value after the first hidden row.
- **Hidden rows keep their values.** The form is still seeded from the song generator when it
  opens, so rows hidden on the pattern form retain what the song holds, and the pattern form
  still records the two final start bars in a new pattern's origin because they are part of that
  stored settings snapshot. Whole-song generation still converts and commits the whole generator
  block from the rows it shows.
- **Presets are unchanged.** Applying a preset writes the same fields on both forms, including
  fields the current form does not show. Those writes are inert for the pattern form's actions.
- **No visibility state anywhere.** Nothing is persisted, nothing is remembered between opens and
  no key reveals hidden rows.
- **Docs are part of the change.** The Generator help topic and README list the field rows and
  action rows per target and say they differ by target; the Song page help and README name the
  entry points for each form (`g`, a preset's `Apply`, the pool's `Generate` button); both note
  the preset clause.
- **No model, storage, generator or provenance change.** No song field, library row, pattern
  origin field, validation range or document version is touched.

## Testing Decisions

A good test here asserts what a composer sees and what a key does through the whole-shell
overlay: the rows rendered for a target, the actions rendered for a target, which row the cursor
can reach, and what running a visible action does. Tests must not enumerate the internal row
lists or assert on private helpers; the row sets are the behaviour, observed through the render
seam.

- **Whole-shell Generator overlay (one seam, reused).** Using the existing app test harness, its
  form-opening helpers, `press` and the buffer/row-text render helpers, cover:
  - the song form renders its rows and `Generate song` only, and renders no `pattern chord`,
    `pattern entry`, `Generate pattern` or `Rebuild accompaniment`;
  - the pattern form renders its rows and both pattern actions, and renders no `bars`,
    `share identical`, `bass final bar`, `drums final bar` or `chord progression`;
  - rows common to both targets render in both, with each rendered label showing its own value
    (a label/value pair after a hidden row must not shift);
  - navigation wraps on the visible list and never lands on a hidden row;
  - `Enter` on the offered action row runs that action and on no other cell runs a removed one;
  - `Ctrl+B` from the song form still rebuilds the selected pool pattern; digits, `Backspace`
    and the transpose commit behave as before on rows that remain;
  - a preset applied on the pattern form leaves the visible pattern rows as today.
- **Help topic render (existing seam, reused).** The rendered Generator topic contains both row
  sets and states that the sets differ by target, and the Song topic names every entry point.
  The rendered non-empty-line count pin and the Generator/Song binding assertions move with the
  new text.
- **README.** No test seam; verified by reading.
- **Migrations.** Existing overlay tests that press `Generate pattern` from a song-target form
  move to the pattern target. The app test harness's shared row-index helper resolves a row
  against the visible list of the open form, not the full field-plus-action list, so
  `select_row` and every test built on it keep selecting the row they name. Both end-to-end
  tests that wrap from `bars` with five `Up` presses to reach `Generate song` re-count against
  the shorter song form; one of them would otherwise press `Enter` on `use 16ths` and silently
  stop generating while its assertion still passed. Any test that assumes the full 26-row list
  or the previous help text is updated to the new contract, never re-pinned to preserve the old
  one.

Prior art: the existing generator overlay tests (row cycling, typed rows, action dispatch, render
assertions), the Song-page key tests, and the help topic render tests.

## Out of Scope

- A manual personal hide list, a "show only rows I use" mode, and any `show all` escape hatch.
- Value-conditional hiding, such as `sub tone` when the layout has no sub lane, or melody rows
  when melody is off.
- Hiding driven by the focused action row instead of the form target.
- Persisting any hidden-row state, and remembering per-song or per-target layout choices.
- Mouse affordances for generator rows.
- New keyboard shortcuts, including any replacement key for the removed action rows; the entry
  point is the Song page's existing `g` and the pool's `Generate` button.
- Target-dependent preset semantics, or presets gaining fields.
- Changes to stored provenance, pattern settings, song files, validation ranges or the document
  format version.
- Changing which generator settings exist, or changing any generator output.
- Moving any field to a different row position within a target's list.

## Further Notes

- The real loss in this change is that `Generate pattern` can no longer be launched from the song
  form. The pool's `Generate` button remains, so the action keeps one entry point rather than
  two.
- The song form's `Ctrl+B` still rebuilds the selected pool pattern, falling back to the first
  pattern when nothing is selected, while that form shows no pattern context. That pre-existing
  oddity is accepted here; removing the shortcut would break a habit the action row never owned.
- Hidden rows on the pattern form are inert except for the stored settings snapshot: the two
  final start bars and `share identical` still survive in a new pattern's origin params, even
  though nothing on that form reads them; the final bars are there for provenance.
- The overlay title already names the target, which is why the silent-overlay decision is
  affordable; a hint line was rejected as permanent chrome on a form whose point is subtraction.
