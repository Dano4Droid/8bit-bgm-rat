Status: ready-for-agent

# Stored Progression Entry Provenance for Generated Patterns

## Problem Statement

A composer who opens the Pattern info popup for a generated pattern cannot see which
chord-progression entry that pattern came from. The popup previously shipped a
display-only inference for this, and for a freshly generated song it effectively always
reports `entry unknown`.

The inference cannot be fixed by matching chords more cleverly. The built-in
progressions reuse the same chord mask for several entries: in the default progression,
entries 0, 2, 4 (a repeat) and 6 share one mask, while entries 1, 3, 5 (a repeat) and 7
share another. A pattern whose single span matches that mask therefore matches several
entries at once, and the true entry is indistinguishable from the others after the fact.
A bar can also span two progression entries, so even a pattern with one stored span does
not necessarily have one originating entry. Provenance that was never recorded cannot be
recovered reliably from the resulting notes or spans.

The composer is left guessing which entry produced a pattern, which is exactly the
question the popup exists to answer when tracing a generated pattern back to its
progression. The entry (or entries) must be recorded when the pattern is generated and
shown from that stored record.

## Solution

Record the originating progression entries on a generated pattern's existing generator
provenance at generation time, and display the stored record in the Pattern info popup
instead of inferring it. Whole-song generation stores, for each pattern it creates, the
distinct entries that contributed to the bar that created the pattern. A one-bar
generated pattern stores the entry selected in the Generator form. Regeneration and
rebuild carry the stored entries forward unchanged, so provenance survives the usual
pattern actions, and saving and reloading a song preserves them.

Stored entries are plain zero-based indices into their progression. Because those
indices are only meaningful while the progression itself is unchanged, chord-progression
editing is locked while the pattern pool is non-empty: the Chords sub-tab stays fully
browsable, but every progression mutation — including reordering the progression list —
is refused with a Library inline error message, pushing no undo step and marking nothing
dirty, until the pool is cleared. The lock is scoped to the Chords sub-tab: previews on
the Bass, Drums and Rhythms sub-tabs (and every other Library page) are unaffected. This
lock is the defence against stale indices; no index remapping and no stable entry ids
are introduced.

The two whole-library actions that can replace progressions behind the editor's back —
Apply to song on the Configs tab and Reset in the Library — get the matching guard.
While the pattern pool is non-empty they may proceed only when the resulting chord
progressions are identical to the current ones — the same progression ids, each with
equal name, bars and entries, with list order ignored (a name-only change counts as an
edit); otherwise they are refused with a message telling the user to clear the pattern
pool first, on the app status line for Apply to song and in the Library inline error
field for Reset. With an empty pool both work exactly as today.

The display-only inference, its tests and its documentation wording are removed. Old
patterns with no stored entries honestly show `entry unknown`; hand-made patterns keep
their existing no-generator-settings line and gain no entry line. Nothing about
chord-span editing or generated notes changes: only provenance is recorded, preserved
and displayed.

## User Stories

1. As a composer, I want the Pattern info popup to show which progression entry a generated pattern came from, so that I can trace any pattern back to its progression without guessing.
2. As a composer, I want freshly whole-song-generated patterns to show their real entry rather than `entry unknown`, so that the popup is useful on a new song.
3. As a composer, I want patterns from the built-in default progression to be identifiable even though several of its entries share the same mask, so that reused masks do not defeat provenance.
4. As a composer, I want a pattern created by a bar that spans two entries to show both entries, so that multi-entry bars are not misreported as coming from one entry.
5. As a composer, I want several stored entries shown as a plural list in ascending order, so that I can read them in progression order.
6. As a composer, I want a single stored entry shown with the singular entry wording, so that one-entry and multi-entry patterns are easy to tell apart at a glance.
7. As a composer, I want displayed entry numbers to be 1-based, so that they match the entry numbering I see in the Library and the Generator.
8. As a composer, I want the entry line to appear right after the progression line in the popup, so that the entry is read in context with its progression.
9. As a composer, I want a hand-made pattern to keep its existing no-generator-settings line and have no entry line, so that the popup never implies generated provenance that does not exist.
10. As a composer, I want a legacy generated pattern with no stored entries to show `entry unknown`, so that missing provenance is reported honestly instead of guessed.
11. As a composer, I want a generated pattern whose origin progression can no longer be resolved to show `entry unknown`, so that the popup never shows a number against a missing progression.
12. As a composer, I want a generated pattern with any out-of-range stored entry index to show `entry unknown`, so that one corrupt index cannot produce a misleading entry number.
13. As a composer, I want whole-song generation to store the distinct entries contributing to the bar that created each pattern, so that provenance reflects the bar that actually created the pattern.
14. As a composer, I want a repeat bar that reuses its source pattern to leave that pattern's provenance as the creating bar's entries only, so that later referencing bars do not rewrite a shared pattern's origin.
15. As a composer, I want identical-bar sharing to keep the creating bar's entry list only, so that sharing a pattern never unions in the entries of bars that merely reuse it.
16. As a composer, I want a one-bar generated pattern to store exactly the entry selected in the Generator form, so that single-pattern provenance matches the user's choice.
17. As a composer, I want Regenerate to preserve a pattern's stored entries, so that rerolling a pattern does not lose where it came from.
18. As a composer, I want Regenerate same seed to preserve a pattern's stored entries, so that seed-stable rerolls keep their provenance too.
19. As a composer, I want Rebuild accompaniment to preserve a pattern's stored entries, so that rebuilding the accompaniment does not erase provenance.
20. As a composer, I want regeneration and rebuild to change nothing about the generated notes beyond their existing behaviour, so that adding provenance never alters how a song sounds.
21. As a composer, I want stored entries to survive saving and reloading the song, so that provenance is part of the song rather than a momentary display.
22. As a composer, I want old song files to load and show `entry unknown` for their patterns, so that adding stored provenance does not break existing songs.
23. As a composer, I want patterns with no stored entries to be saved without an entries record, so that legacy and unknown provenance stays compact and unambiguous.
24. As a composer, I want to keep browsing the Chords sub-tab while patterns exist — selecting progressions, switching sub-tabs, and opening item and editor views — so that locking edits does not make the library opaque (previews on the Bass, Drums and Rhythms sub-tabs are unaffected by the Chords lock).
25. As a composer, I want every chord-progression mutation refused while the pattern pool is non-empty — adding, copying, deleting, renaming and reordering the progression list, and every editor edit — so that stored entry indices can never drift out from under existing patterns.
26. As a composer, I want adding a progression refused while patterns exist, so that the progression list indices and identities patterns point into stay frozen.
27. As a composer, I want copying a progression refused while patterns exist, so that a copy cannot disturb the progressions patterns were generated from.
28. As a composer, I want deleting a progression refused while patterns exist, so that no stored entry can be left pointing at a vanished progression by editing.
29. As a composer, I want renaming a progression refused while patterns exist, so that progression identity is untouched for as long as patterns reference it.
30. As a composer, I want bars changes refused while patterns exist, so that the entry layout a stored index refers to cannot be reshaped underneath a pattern.
31. As a composer, I want entry add and entry delete refused while patterns exist, so that inserting or removing an entry cannot shift every later stored index.
32. As a composer, I want entry kind toggles and repeat-target changes refused while patterns exist, so that what an entry resolves to stays as generated.
33. As a composer, I want entry step changes refused while patterns exist, so that entry positions cannot move relative to stored provenance.
34. As a composer, I want mask edits refused while patterns exist (including any resulting base change), so that the chord content behind a stored entry stays as generated.
35. As a composer, I want a refused chord mutation to explain itself in the Library inline error field, and a refused Reset to do the same, while a refused Apply to song explains itself on the app status line, so that I know editing is locked and that clearing the pattern pool is the way to unlock it.
36. As a composer, I want refused chord mutations to push no undo step and mark nothing dirty, so that a blocked keystroke leaves no phantom edit to undo or lose.
37. As a composer, I want chord editing to work exactly as today once the pattern pool is empty, so that clearing the pool is a complete and obvious unlock.
38. As a composer, I want deleting a progression with an empty pool to keep respecting the existing reference guards for the generator and presets, so that today's protections are not lost with the lock lifted.
39. As a composer, I want Apply to song to still apply non-chord library changes while patterns exist when the progressions are identical, so that the guard blocks only what would invalidate provenance.
40. As a composer, I want Apply to song refused while patterns exist when it would add, remove or edit a progression (including a name-only change), with a message on the app status line telling me to clear the pattern pool first, so that a template cannot silently invalidate stored entries.
41. As a composer, I want Library Reset refused under the same conditions and with the same message in the Library inline error field, so that restoring built-ins cannot bypass the chord lock (including when Reset would merely restore a built-in progression's name).
42. As a composer, I want a progression-list ordering difference that changes no progression content to count as identical for Apply and Reset, so that harmless ordering differences do not block library actions, even though reordering the list in the Chords editor is itself refused while patterns exist.
43. As a composer, I want Apply to song and Reset to work exactly as today when the pattern pool is empty, so that the guard never obstructs work on a song with no patterns to protect.
44. As a composer, I want the Pattern-target Generator form and the tracker chord-span entry default to keep their current behaviour, so that this change stays limited to provenance and its display.
45. As a developer, I want the entries recorded on the pattern's existing generator provenance in ascending, deduplicated order, so that there is one authoritative provenance record per pattern.
46. As a developer, I want no format version bump for the new list, so that the additive, backward-compatible change needs no migration.
47. As a developer, I want no index remapping and no stable entry ids, so that the chord edit lock carries the whole stale-index defence and the design stays small.
48. As a developer, I want the display-only inference and its documentation removed entirely, so that stored provenance is the single source of truth and no fallback guessing remains.
49. As a maintainer, I want the user manual and in-app help to describe stored (never inferred) entries, the chord editing lock, and the Apply and Reset behaviour, so that the documented contract matches the app.
50. As a maintainer, I want the feature tested at the existing app-level seam with its existing helpers, with the sole exception of extending the existing generator split unit test for identical-bar sharing, so that no parallel test architecture or new test modules are introduced.

## Implementation Decisions

- **Stored entry list.** Add an entries list to the per-pattern generator provenance:
  zero-based progression entry indices, kept sorted ascending and deduplicated. An empty
  list means the entry provenance is unknown. On disk the list defaults to empty when
  absent and is omitted entirely when empty, and there is no format version bump: the
  addition is additive and backward compatible, so existing song files load unchanged
  and their patterns simply have unknown entries.
- **Whole-song capture.** Whole-song generation stores, on each pattern it creates, the
  distinct progression entries contributing to the bar that created the pattern. A bar
  can contribute more than one entry — the default progression's last bar contributes
  its final two entries — and all of them are stored. Repeat bars and identical-bar
  sharing reuse the pool pattern created by an earlier bar, and that pattern keeps only
  the creating bar's entry list: definition provenance, never the union of entries from
  later bars that merely reference it.
- **One-bar capture and preservation.** Generating a single pattern stores exactly the
  entry selected in the Generator form. Regenerate, Regenerate same seed and Rebuild
  accompaniment carry the previous pattern's entries into the fresh origin unchanged.
  Generation output is otherwise untouched: no generated note, span or sharing decision
  changes because provenance is recorded.
- **No remapping.** No index remapping and no stable entry ids are added. Stored indices
  cannot drift through the Library editor because chord-progression editing is locked
  while patterns exist, as decided below; that lock is the only stale-index defence.
- **No inference, no backfill.** Legacy patterns with an empty entry list stay unknown:
  nothing is inferred from spans and nothing is backfilled on load. The current
  display-only inference is removed outright — its code, its tests and its
  manual and help wording — and no inference fallback is kept anywhere.
- **Popup display.** For a generated pattern (generator origin present), the popup shows
  an entry line immediately after the progression line. When the entry list is non-empty,
  the origin progression resolves, and every stored index is within that progression's
  entry list, the line reads `entry <n>` for one stored index or `entries <n>, <m>` for
  several (comma-and-space separated, 1-based and ascending, with no suffix). In every
  other case for a generated pattern — empty list, unresolvable progression, or any
  out-of-range index — the line reads
  `entry unknown`. A hand-made pattern keeps its existing no-generator-settings line and
  gets no entry line at all. The popup stays read-only and changes nothing else.
- **Chord edit lock — scope.** While the open song's pattern pool is non-empty, the
  Library Chords sub-tab remains fully viewable and browsable: selection, sub-tab
  switching, and opening item and editor views all work as today. Only mutation is
  refused. The lock is scoped to the Chords sub-tab: previews on the Bass, Drums and
  Rhythms sub-tabs, and every other Library page, are unaffected.
- **Chord edit lock — mutations.** Every chord-progression mutation is refused until the
  pool is empty, through every route the Library offers (list keys, the action bar, the
  shared name editor, mouse clicks, and the generic list actions): adding, copying,
  deleting, renaming and reordering the progression list (Ctrl+Up/Ctrl+Down included);
  changing its bar count; adding and deleting entries; toggling an entry's kind,
  including repeat-target changes; changing an entry's step; and mask edits (including
  any resulting base change) — and any other chord-progression mutation the editor
  offers. Only an empty pool allows chord edits: clearing the pool is the complete
  unlock. Each refusal shows a clear message in the Library inline error field, pushes
  no undo snapshot and does not mark the song dirty. When the pool is empty, Chords
  editing works exactly as today, including the existing reference guards that refuse
  deleting a progression still used by the generator or presets.
- **Whole-library replacement guard.** Apply to song on the Configs tab and Reset in the
  Library can replace chord progressions behind the editor's back, so both are guarded
  the same way. With a non-empty pattern pool they may proceed only when the resulting
  chord progressions are identical to the current ones — the same progression ids, each
  with equal name, bars and entries, with progression-list order ignored: a pure
  ordering change with no content change does count as identical, while a name-only
  change does count as an edit (so a Reset that would merely restore a built-in
  progression's name is refused). If any progression would be added, removed or edited,
  the action is refused with a message telling the user to clear the pattern pool first
  — on the app status line for Apply to song, in the Library inline error field for
  Reset. When the progressions are identical, non-chord library changes in the same
  action still apply.
  With an empty pool both actions work exactly as today. Deleting a whole progression
  remains governed by the existing reference guards, which are unchanged by this feature.
- **Scope boundary.** This change is provenance storage and maintenance plus popup
  display only. The Pattern-target Generator form is not prefilled from a pattern's
  origin — neither its chord and entry fields nor any other origin parameters — and the
  tracker chord-span editor's entry default is unchanged; both keep their current
  behaviour. Chord-span editing behaviour and generated notes are unchanged.
- **Documentation.** The user manual's Pattern info popup text is rewritten to describe
  stored rather than inferred entries; the Library Chords editing lock, the Configs Apply
  behaviour and the Library Reset behaviour are documented; and the in-app help topics
  for the popup, Library and Configs say the same.

## Testing Decisions

A good test here drives observable behaviour through the app-level seam and asserts what
the user can see or save: popup text, stored provenance on patterns, refusal messages
(inline error field or app status line, per the surfaces decided above), dirty and undo
outcomes, refusal of edits, and save-and-reload round trips. It does not assert private
helper structure. All new tests live at that seam using the existing app, generated,
press and draw helpers and page-text reading; no new test modules are introduced, and
existing generator and model unit tests receive compile-only updates for the new field,
with one allowed extension and no other new lower-level tests: the existing generator
split unit test may gain a provenance assertion for identical-bar sharing, because
app-level whole-song generation cannot reliably force identical bars.

- **Whole-song provenance.** Generate a song with the default progression over eight
  bars through the app seam. The pool holds six patterns, ids 0..5, created by bars
  0, 1, 2, 3, 6 and 7 (bar 4 reuses bar 0's pattern, id 0, and bar 5 reuses bar 1's
  pattern, id 1) and carrying stored entries [0], [1], [2], [3], [6] and [7, 8]
  respectively; the arrangement's pattern ids per bar 0..7 are [0, 1, 2, 3, 0, 1, 4, 5].
  Assert the popup
  shows `entry 1`, `entry 2`, `entry 3`, `entry 4` and `entry 7` for the single-entry
  patterns and `entries 8, 9` for the last bar's pattern, and never reports all-unknown
  for a fresh song.
- **Repeat and shared patterns.** At the app seam, assert the repeat bars reuse the
  creating bars' patterns with the creating bars' entry lists only ([0] and [1], never
  a union across referencing bars). For identical-bar sharing, extend the existing
  generator split unit test (the one allowed lower-level exception above) to assert a
  shared pattern keeps only its creating bar's entry list.
- **One-bar actions.** Assert Generate pattern stores its form-selected entry, and that
  Regenerate, Regenerate same seed and Rebuild accompaniment each preserve it. Assert a
  save and reload round-trips the stored entries.
- **Unknown cases.** Assert a legacy pattern with an empty entry list shows
  `entry unknown`; a hand-made pattern shows no entry line; and a generated pattern whose
  origin progression is missing, or with any out-of-range stored index, shows
  `entry unknown`. The inference-era popup tests are replaced by these stored-provenance
  expectations at the same seam.
- **Chord lock.** With a non-empty pool, probe each mutation family — progression add,
  copy, delete, rename and list reorder; bars changes; entry add and delete; entry kind
  toggle and repeat-target changes; entry step changes; mask edits (including any
  resulting base change) — and assert each is refused: progression content and list
  order unchanged, the refusal in the Library inline error field, no dirty flag, no
  undo step pushed. Probe add, copy, delete and rename through the list focus and the
  action bar (the generic Library routes, including the shared name editor), not only
  through direct editor keys, and probe at least one mask edit through a mouse click.
  Assert browsing still works: selection, sub-tab switching and opening item and editor
  views on Chords, and previews on Bass, Drums and Rhythms. With an empty pool, assert
  the same edits (reorder included) succeed as today.
- **Apply and Reset guard.** With a non-empty pool, assert Apply to song and Reset are
  refused when the resulting progressions differ (added, removed, or edited — a
  name-only change included, including a Reset that would only restore a built-in
  name), with the clear-the-pool-first message on the app status line for Apply to song
  and in the Library inline error field for Reset; assert both apply when progressions
  are identical (same ids, equal name/bars/entries), including non-chord changes in the
  same action, and that an ordering-only difference does count as identical; assert
  both always apply as today when the pool is empty.
- **Prior art.** The existing pattern-info popup tests and Library Chords tests at the
  app seam are the model: they already open the popup, read page text, drive the Library
  by keys and assert dirty and undo state. Reuse them and their helpers rather than
  building a new harness.

## Out of Scope

- Prefilling the Pattern-target Generator form from a pattern's origin, whether the
  chord and entry fields or any other origin parameters; the form keeps its current
  behaviour.
- Changing the tracker chord-span editor's entry default.
- Inferring, guessing or backfilling entries for legacy patterns, including any
  best-effort display fallback for missing or out-of-range stored indices.
- Remapping stored indices when a progression changes, and stable entry ids of any kind.
- Any change to chord-span editing behaviour, generated notes, repeat-bar or
  identical-bar sharing semantics, or playback and export behaviour.
- New entry displays beyond the Pattern info popup, such as pool columns or tracker
  header segments.
- Weakening or removing the existing reference guards for deleting a progression used by
  the generator or presets.
- A format version bump or any breaking migration of existing song files.

## Further Notes

- The inference fails for structural reasons, not tuning reasons: the default
  progression's entries 0, 2, 4 (repeat) and 6 share one mask and entries 1, 3, 5
  (repeat) and 7 share another, so a matching span is ambiguous by construction, and a
  bar spanning two entries has no single true answer. Stored provenance at generation
  time is the only reliable source.
- Stored indices are trustworthy only because the lock freezes progressions while any
  pattern exists to reference them. Clearing the pattern pool is the user's unlock, and
  each refusal message — Library inline error field for Chords edits and Reset, app
  status line for Apply to song — should say so plainly.
- The Apply and Reset guard compares resulting progressions by id, requiring equal name,
  bars and entries per id and ignoring list order, because reordering alone cannot
  invalidate a stored index within its own progression (reordering the list in the
  Chords editor is nevertheless refused while patterns exist, like every other
  progression mutation; only an empty pool allows chord edits).
- Backward compatibility is additive: old files load with empty (unknown) entry lists,
  new files omit the list when empty, and no version bump or migration is needed.
- Documentation updates are part of the work: the manual's popup, Library Chords,
  Configs Apply and Library Reset wording, and the matching in-app help topics, including
  removing every claim that the entry is inferred.
- Leave unrelated working-tree changes untouched and do not commit or push as part of
  implementing this spec.
