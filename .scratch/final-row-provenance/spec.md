Status: ready-for-agent

# Final Bass and Drum Row Provenance

## Problem Statement

The song generator chooses a bass pattern's `basic` or `final` row from the absolute song
bar: `basic` for bars 1-7 and `final` from bar 8 onward. It chooses a drum pattern's row
with a separate fixed rule: `basic` for the first three bars of every four, `final` on
the fourth. Those choices are consumed while generating the song and baked into the
pattern's steps. Nothing records which row produced a given pattern.

Single-pattern regeneration is therefore lossy. **Regenerate**, **Regenerate same seed**
and **Rebuild accompaniment** run a one-bar generation path, so they always read `basic`.
A pattern that the whole-song generator created from a `final` bar becomes `basic` after
regeneration even though nothing else about it changed. The user has no way to see which
row a pattern was generated from, no way to preserve it through regeneration, and no way
to deliberately switch a pattern between `basic` and `final`.

The generator also hard-codes where `final` begins. A composer cannot say, for example,
"start the final bass at bar 12" or "never use the final drums" without editing the
source.

## Solution

Add two song-generator settings — **bass final bar** and **drums final bar** — displayed
and edited in the Generator form. Both are 1-based bar numbers; `0` means "never use
`final`". The defaults preserve today's generated bass and drum step content: bass final
starts at bar 8, and drums final starts at bar 4 and repeats every fourth bar after that.
A start beyond the song's bar count simply means that lane never reaches `final`.
Identical-bar sharing may produce different pattern identities from today only where two
bars have matching content but different recorded row choices; the steps themselves are
unchanged.

Whole-song **Generate song** computes the effective bass and drum row for every generated
bar from those settings and stores both choices on the pattern's generation provenance.
The pool, arrangement and chord-repeat behaviour are otherwise unchanged: repeat bars
reuse their source pattern, and identical-bar sharing treats bars with different row
choices as distinct.

**Generate pattern** records `basic` for both lanes because it has no song-bar context.
**Regenerate**, **Regenerate same seed** and **Rebuild accompaniment** read the pattern's
stored choices instead of the one-bar default, so regeneration preserves what the song
generator created.

On the Song page, with a generated pool pattern selected, `b` toggles that pattern's bass
regen row and `d` toggles its drums regen row. Toggling only stores the choice: it does not
rewrite the current bass or drums lane. The next regeneration or rebuild applies it. The
toggle is one undoable song edit and marks the song dirty. Hand-made patterns have no
generator provenance and therefore no toggle. The pattern-info popup reports the stored
choices as the regeneration rows, for example `regen row final`, making clear that the
current steps change only after regeneration. Shared pattern ids keep one choice, so every
arrangement slot using that pattern is affected.

## User Stories

1. As a composer, I want to choose the bar where the final bass row begins, so that the
   bass variation starts where the music needs it rather than at a fixed bar.
2. As a composer, I want to choose the bar where the final drum row first appears, so that
   the drum fill lands on the right phrase boundary.
3. As a composer, I want the final drum row to continue on every fourth bar after its
   start, so that the existing periodic drum feel is preserved while I move its phase.
4. As a composer, I want the default settings to choose the same rows and produce the same
   bass and drum step content as today, so that existing songs sound unchanged unless I
   move the final rows.
5. As a composer, I want `0` to mean "never use final" for either lane, so that I can keep
   a song entirely on the basic rows without relying on an out-of-range bar number.
6. As a composer, I want a start bar beyond the song length to mean no final for that
   lane, so that shortening or lengthening a song does not require a different sentinel.
7. As a composer, I want the Generator form to show both final start bars, so that all
   generation policy is in one place.
8. As a composer, I want to type the start bars digit by digit and zero them with
   Backspace, so that editing matches the existing `seed` and `bars` rows.
9. As a composer, I want `0` displayed as `never`, so that the disabled state is obvious.
10. As a composer, I want the two rows next to the bass and drums selectors, so that I
    find them without scanning the whole form.
11. As a composer, I want whole-song generation to record the effective bass row on every
    generated pattern, so that the choice is not lost when I later regenerate one pattern.
12. As a composer, I want whole-song generation to record the effective drum row on every
    generated pattern, so that drum provenance is preserved too.
13. As a composer, I want a single generated pattern to start on the basic rows, so that
    one-bar generation does not guess at a song position.
14. As a composer, I want Regenerate to keep a pattern's stored bass row, so that a
    pattern born from a final bar stays final.
15. As a composer, I want Regenerate to keep a pattern's stored drum row, so that drum
    fills do not disappear after a reroll.
16. As a composer, I want Regenerate same seed to keep both stored rows, so that I can
    vary the melody without changing the accompaniment character.
17. As a composer, I want Rebuild accompaniment to use the stored rows, so that a
    rebuild is not a silent downgrade to basic.
18. As a composer, I want to toggle a pattern's bass row on the Song page, so that I can
    override the generated choice before the next regeneration.
19. As a composer, I want to toggle a pattern's drum row on the Song page, so that bass
    and drum choices remain independent.
20. As a composer, I want toggling to leave the current steps untouched, so that switching
    a setting does not unexpectedly rewrite music I may have edited.
21. As a composer, I want a status message after toggling, so that I know the new regen
    row and that regeneration applies it.
22. As a composer, I want the pattern-info popup to show both stored regen rows, so that I
    can inspect a pattern before regenerating it.
23. As a composer, I want the labels to say "regen row", so that the value is not mistaken
    for the row that is currently playing.
24. As a composer, I want toggling to affect every arrangement slot that uses the pattern,
    so that a shared pattern stays coherent.
25. As a composer, I want copied patterns to inherit both row choices, so that a copy
    starts from the same accompaniment policy as its source.
26. As a composer, I want the copy's choices to be independently togglable afterward, so
    that experimenting with one copy does not change the original.
27. As a composer, I want toggling to be undoable, so that `Ctrl+Z` restores the previous
    choice.
28. As a composer, I want toggling to mark the song dirty, so that leaving the song warns
    me before the change is lost.
29. As a composer, I want hand-made patterns to have no row settings, so that the UI does
    not imply provenance or regeneration that does not exist.
30. As a composer, I want repeat bars to reuse their source pattern's choices, so that a
    repeated chord section does not grow a conflicting second provenance.
31. As a composer, I want identical bars with different row choices to remain separate
    patterns, so that later regeneration cannot silently change another arrangement slot.
32. As a composer, I want old song files to keep loading, so that adding provenance does
    not make my library unreadable.
33. As a composer, I want old patterns without stored choices to regenerate as `basic`, so
    that old songs keep today's regeneration behaviour.
34. As a composer, I want presets to keep their current meaning, so that applying a preset
    does not unexpectedly move the final bass or drum rows.
35. As a composer, I want the Generator form opened for one new pattern to still show the
    whole-song rows for now, so that the row list stays stable until a dedicated pattern
    form exists.
36. As a developer, I want the row decision taken from one parameterized accompaniment
    seam, so that whole-song generation and one-bar regeneration cannot drift into two
    different rules.
37. As a developer, I want the stored choice and the generation settings to be serde
    defaults, so that old song files and old pattern origins load without a migration.
38. As a developer, I want the generator provenance to remain the single place that
    records how a pattern was generated, so that no second per-pattern settings record is
    introduced.
39. As a maintainer, I want the help overlay and README to document the new rows, the
    toggles and the regen-row wording, so that the documented key contract matches the
    app.
40. As a maintainer, I want the existing generator and whole-shell test seams reused, so
    that the feature does not add a parallel test architecture.

## Implementation Decisions

- **Model fields.** Add `bass final bar` and `drums final bar` to the song generator and
  to the per-pattern generator parameter snapshot. Both are unsigned bar numbers, default
  to `8` and `4` respectively, and deserialize missing values to those defaults. They are
  copied from the song generator into each pattern's origin exactly like the other
  generator fields. The shared generator range validation checks both values as
  `0..=256` for the song block and for every pattern-origin parameter snapshot, so a
  hand-edited document cannot load a value the form cannot display. Serde defaults cover
  only deserialization: every direct constructor must set the values explicitly, including
  new-song creation, the preset-seeded Generator form and test fixtures. The per-pattern
  parameter snapshot's documentation must explain that the final bars are recorded for
  provenance even though one-bar regeneration does not consume them.
- **Row choice type.** Add one shared row-choice enum with `Basic` and `Final` variants.
  Store one on each pattern origin for bass and one for drums. Missing values deserialize
  to `Basic`, covering old patterns whose provenance predates the field.
- **Presets.** Presets keep their current fields and behavior. Applying a preset does not
  change either final start bar.
- **Whole-song row rules.** Work in 1-based song bars. A start of `0` means the lane never
  uses `final`. Otherwise bass uses `final` when the bar is at or after its start. Drums
  use `final` when the bar is at or after their start and the offset from the start is a
  multiple of four; all other bars use `basic`. A start greater than the bar count yields
  no `final` bars. The defaults choose the same rows and step content as today; only the
  choice-inclusive sharing rule can change pattern identity.
- **Accompaniment seam.** Parameterize the accompaniment generation so each bar's bass
  and drum row come from explicit choices rather than hard-coded bar arithmetic inside
  the engine. Whole-song generation computes the choices per bar from the two settings.
  One-bar generation receives the pattern's stored choices.
- **Whole-song provenance.** The bar data used for splitting carries the two choices, and
  pattern origins record them. Identical-bar sharing compares the choices along with
  steps, chord spans and layout, so equal content with different choices becomes separate
  patterns. A repeat bar's bar data carries the source bar's choices, not its own computed
  rule, so a later content-identical bar can only adopt a pattern whose stored choice
  matches the row that produced those steps. Repeat bars continue to reuse the source bar's
  pattern id and therefore its choices.
- **One-bar behavior.** New single-pattern generation records `Basic` for bass and drums
  and ignores the two final start bars. Regeneration and rebuild read the pattern origin's
  stored choices and carry them to the new origin. A pattern with no origin regenerates and
  rebuilds with `Basic` for both rows, and its new origin records those choices. `Rebuild
  accompaniment` uses the stored choices when re-rolling bass and drums; melody, sub and
  reverb follow their existing rebuild behavior.
- **Generator form.** Add `bass final bar` after `bass quantize` and `drums final bar`
  after `drums`. They are typed numeric rows: digits accumulate, Backspace zeroes, the
  value clamps to `0..=256`, and `0` renders as `never`. `Left` and `Right` are no-ops on
  these rows, as they are on `seed` and `bars`; `Enter` is also a no-op here, unlike `seed`
  (which rerolls) and `bars` (which clears its error). Editing either row follows the
  existing manual-edit rule that drops the preset shortcut. Both rows remain visible for
  both generator targets for now, even though one-bar generation ignores them.
- **Song-page toggle.** With the Song page's pool pane focused and a generated pattern
  selected, `b`/`B` toggles the bass regen row and `d`/`D` toggles the drums regen row.
  Like the other page letters, Shift is accepted but Control and Alt are reserved by the
  shell. The keys do nothing for hand-made patterns. Toggling stores the new choice, pushes
  one undo snapshot, marks the song dirty, and shows a status message naming the lane, the
  new row and the need to regenerate; the status is set after marking edited, which clears
  the previous message. It does not touch the pattern's steps. `d` continues to duplicate
  only when the arrangement pane has focus.
- **Pattern-info popup.** Append the stored choices to the existing bass and drums lines,
  keeping every current field including bass quantize. Rendered examples:
  `bass 4  Bass 5  quantize 14 · regen row basic` and
  `drums 4  Drums 5 · regen row basic`; the marker changes to `final` for a `Final`
  choice. Hand-made patterns keep their existing no-origin message and gain no row marker.
  No other popup behavior changes; it stays read-only.
- **Other surfaces.** The pool table and tracker header gain no new columns or segments.
  The pattern pool and arrangement continue to reference the same pattern objects, so a
  choice is pattern-level, not slot-level.
- **Compatibility.** Old songs load with the new generator settings defaulted to `8` and
  `4`. Old patterns load with both row choices defaulted to `Basic`, so their next
  regeneration matches today's behavior. The original `final` provenance of an old
  pattern cannot be reconstructed and is explicitly not guessed.
- **Docs.** Update the Generator topic, the Song page key list, the pattern-info popup
  description and the README's Song, Generator and pattern sections for the two rows, the
  `b`/`d` toggles, the `0 = never` rule and the regen-row wording. State explicitly that
  the two rows govern whole-song generation only and that one-bar actions use the
  pattern's stored regen rows.

## Testing Decisions

A good test drives observable behaviour through public seams: generator functions for
pattern content and provenance, whole-shell key/render seams for UI and persisted app
state, and serde round trips for file compatibility. Tests should assert row choices,
generated bass/drum content, status and popup text, dirty/undo outcomes and defaults, not
private helper structure or hard-coded helper call counts.

- **Generator API seam.** Exercise whole-song generation at a small bar count with
  different start settings, then assert each pattern origin's stored bass and drum rows
  and the resulting bass and drum lanes. Cover: the defaults choose the same rows as the
  old rule (bass final at bar 8; drums final every fourth from bar 4), relying on those
  explicit per-bar choice assertions plus the existing generator content tests rather than
  a new content golden; bass `final` starts at the chosen bar; drums `final` starts at the
  chosen bar and repeats every fourth bar; `0`
  disables final per lane; a start beyond the bar count produces no final; repeat bars
  carry the source bar's choices; a later content-identical bar cannot adopt a repeat
  bar's pattern with a conflicting choice; identical content with different choices is not
  shared through the crate-internal split seam or a library fixture whose basic/final
  rows produce the same steps. Exercise one-bar generation, regeneration (including same
  seed) and rebuild: new patterns record `basic`; a pattern with no origin regenerates and
  rebuilds as `basic` and gains an origin with those choices; stored choices are preserved
  and a `Final` stored choice actually reads the final row, even when the parameter
  snapshot's final start bars would otherwise imply `basic`; rebuild keeps melody/sub/reverb
  behavior while changing bass and drums per the stored choices.
- **Whole-shell input and render seam.** With a generated song open on the Song page, use
  the existing key helpers: `b`/`B` and `d`/`D` toggle from pool focus; status names the
  lane and regen row; the dirty flag is set; one undo restores the earlier choice;
  arrangement focus still uses `d` for duplicate; a hand-made pattern ignores both keys,
  changes neither choice, pushes no undo snapshot and does not set dirty. Capture the
  pattern's steps before and after each toggle in both directions and assert byte equality,
  and assert the other lane's stored choice is untouched. Verify a copied pattern inherits
  both choices and can then be toggled independently, and that a pattern id shared by two
  arrangement slots observes the same regenerated steps. Verify applying a preset leaves
  both start bars unchanged. Render the pattern-info popup and assert the exact `regen row`
  text for both choices, including the retained quantize field, and the no-marker case for
  a hand-made pattern. Render the Generator form and assert both rows, their defaults,
  typed values, clamping, `never` rendering, Backspace zeroing, no-op Left/Right/Enter,
  preset-drop behavior and that a new song starts at `8`/`4`.
- **Serialization seam.** Round-trip a song generator and a pattern origin with explicit
  values. Deserialize a whole song document missing the new fields and assert defaults
  `8`, `4`, `Basic`, `Basic`; also assert that an out-of-range start (`257`) is refused by
  song validation for both the generator block and an origin snapshot. Keep the existing
  field-order/serialization expectations updated only where the new fields legitimately
  change JSON.
- **Prior art.** Reuse the existing generator unit tests, whole-shell `draw`/`row_text`
  tests, `press`/`press_with` input helpers, and model serde tests. The existing
  `share_identical_toggle_controls_accidental_duplicates` split fixture manually builds
  identical bars; set its drums final bar to `0` (or equalize both choices) so it keeps
  testing content sharing rather than choice sharing. No new test seam is introduced.

## Out of Scope

- Per-arrangement-slot row choices. The choice is stored on the pattern.
- Recovering or inferring the original row of patterns saved before this feature; old
  patterns default to `basic`.
- Adding the two start bars to presets or built-in preset assets.
- Hiding the two whole-song rows or building a separate single-pattern Generator form;
  that is a possible follow-up.
- A tracker-header indicator, pool-table columns or any other new at-a-glance display.
- Mouse controls for the toggle.
- Any change to the bass or drum libraries' row content, the default rules' output, or
  playback/export behavior.
- Migrating existing `.bgmrat` files or bumping the document format version solely for
  these defaults.
- Changing which pattern actions exist, their seed rules or their undo granularity.

## Further Notes

- At the defaults (`bass final bar = 8`, `drums final bar = 4`, `0` unused), generated
  bass and drum step content must be indistinguishable from today. Pattern identities may
  differ only where choice-inclusive sharing separates otherwise identical bars. The
  feature changes provenance and regeneration, not the default steps.
- The `0 = never` value is deliberate: a 256-bar song otherwise has no out-of-range bar
  number available to disable a lane.
- Old patterns originally generated from `final` will regenerate as `basic` once, unless
  the user toggles them first. This limitation is expected and should be visible in the
  help/docs wording rather than hidden.
- The toggle is a stored setting, not an immediate edit. The `regen row` wording exists
  specifically to avoid claiming what the current steps play.
- The two rows currently appear for both generator targets because the form has one row
  list. If the form later splits by target, one-bar generation will already ignore the
  rows correctly.
- No new UI surface is added beyond two form rows, two Song-page keys and the existing
  popup lines. The work remains within the model, generator, Song page and Generator form.
