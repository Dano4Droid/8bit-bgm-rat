Status: ready-for-agent

# Override Screen Baseline Column, Seed-Freeze Toggle, and Single Tracker Regenerate Key

## Problem Statement

The Regeneration overlay (`Ctrl+E`) shows only sparse overrides: unset fields
read `unchanged`, so the user cannot see what value regeneration will actually
inherit for each field. To reuse a pattern's existing seed, the user must
switch to the old `Ctrl+Shift+R` second shortcut in the Tracker, which is a
separate key for "stored seed" and is easy to confuse with `Ctrl+R` (new
seed). Once the overlay can set an explicit seed, the extra shortcut is
redundant.

Users need to:

- see, next to every override field, what value that field would take when it
  is not overridden (the inherited baseline), without changing the field;
- freeze the seed at the pattern's existing seed from the overlay with one
  key, and unfreeze it with the same key;
- have a single Tracker regenerate key (`Ctrl+R`) that always applies exactly
  what is set in the overlay, rather than choosing between two seed keys.

## Solution

Three additive changes to the Regeneration overlay and the Tracker quick key:

1. **Read-only baseline column.** The overlay gains a second, read-only value
   column on the 12 override rows showing the effective parameter value used
   when that field is not overridden (the pattern's stored `origin` params, or
   the song generator params for an origin-less pattern). The existing editable
   value column stays first. Seed, freeze, and action rows leave the baseline
   column blank.
2. **Seed-freeze toggle (`Ctrl+S`).** In the overlay, `Ctrl+S` fills the `seed`
   row with the pattern's existing seed (origin seed if present, otherwise the
   song generator seed) so regeneration reuses it. Pressing `Ctrl+S` again
   while the row holds that existing seed clears the `seed` row back to blank.
3. **One Tracker regenerate key.** The Tracker binds only `Ctrl+R`; it
   regenerates using the retained overlay form exactly (explicit seed if
   entered, otherwise the `keep seed` toggle; always retained overrides and
   freeze toggles). `Ctrl+Shift+R` is unbound in the Tracker. The Generator
   overlay's own `Ctrl+R`/`Ctrl+Shift+R` path is unchanged.

Closing the Tracker-opened overlay with `Esc` or the `Close` row continues to
retain the values (seed, keep seed, overrides, freeze) for `Ctrl+R` without
regenerating;
documentation now states explicitly that `Esc` keeps the values rather than
resetting them. Song-page overlays still discard on close.

## User Stories

1. As a GUI user, I want a second read-only column on the override rows so
   that I can see what each field inherits when I leave it `unchanged`.
2. As a GUI user, I want that baseline value to come from the pattern's stored
   origin params/rows when the pattern has an origin, so that it reflects what
   regenerating this pattern without overrides would actually use.
3. As a GUI user, I want origin-less patterns to show the song generator params
   and `Basic` rows as their baseline, so that the column matches the existing
   origin-less fallback.
4. As a GUI user, I want the layout row's baseline to be the effective layout
   used when the layout override is unset (the stored pattern layout if set,
   otherwise the baseline params layout), so that the column agrees with
   regeneration.
5. As a GUI user, I want baseline values formatted exactly like editable values
   (library names with ids, `+n`/`-n` transpose, `on`/`off`, row labels, layout
   text), so that both columns are comparable at a glance.
6. As a GUI user, I want the baseline shown whether the field is currently
   overridden or still `unchanged`, so that I can see the change I'm making
   against what it replaces.
7. As a GUI user, I want seed, freeze, and action rows to leave the baseline
   column blank, so that no misleading baseline appears for non-parameter rows.
8. As a GUI user, I want an aligned header line naming the value and baseline
   columns and a visually secondary (dimmed) baseline column, so that two
   adjacent values are not ambiguous.
9. As a GUI user, I want existing overlay behavior (editability, cycling,
   `unchanged` sentinel, preview, commit) unchanged by the new column, so that
   I learn nothing new to keep doing what worked.
10. As a GUI user, I want `Ctrl+S` in the overlay to copy the pattern's existing
    seed into the `seed` row, so that I can regenerate with the same seed
    without retyping a 20-digit number.
11. As a GUI user, I want pressing `Ctrl+S` again while the `seed` row holds
    that existing seed to clear the row, so that freezing and unfreezing the
    seed is one toggle key.
12. As a GUI user, I want `Ctrl+S` on a manually typed seed (not the existing
    seed) to replace it with the existing seed, and the next `Ctrl+S` to clear
    it, so that the toggle is predictable from any entered value.
13. As a GUI user, I want the existing seed for `Ctrl+S` to be the pattern's
    origin seed when present, otherwise the song generator seed, so that it
    matches the seed baseline the quick path already uses.
14. As a GUI user, I want `Ctrl+S` to work in the overlay whether opened from
    the Song page or the Tracker, so that seed freezing behaves the same
    everywhere.
15. As a GUI user, I want a `Ctrl+S`-filled seed to behave like a typed
    explicit seed (`keep seed` row shows `(seed set)`, preview/commit use it
    verbatim), so that there is only one seed-override concept.
16. As a GUI user, I want `Ctrl+S` to clear any stale preview/error feedback
    like other edits, so that the result block never describes the previous
    input.
17. As a Tracker user, I want `Ctrl+R` to always apply the retained overlay
    form (explicit seed, `keep seed` when the seed is blank, overrides and
    freeze toggles), so that one key matches what I set in the overlay.
18. As a Tracker user, I want `Ctrl+Shift+R` to do nothing in the Tracker, so
    that there is no confusing second seed shortcut.
19. As a Tracker user with no retained form for the current pattern, I want
    `Ctrl+R` to keep today's plain behavior (new/next seed, no overrides, no
    freeze), so that untouched patterns regenerate as before.
20. As a Tracker user, I want `Esc` and the `Close` action in the
    Tracker-opened overlay to save the form without regenerating, so that I can
    set values now and press `Ctrl+R` later.
21. As a Tracker user, I want the documentation and in-app help to say that
    `Esc`/`Close` keep the entered values for `Ctrl+R` rather than resetting
    them, so that I do not fear losing my settings.
22. As a Tracker user, I want `Commit regeneration` in the overlay to still
    regenerate immediately and `Preview candidate` to stay dry-run, so that
    nothing changes about explicit actions.
23. As a Song-page overlay user, I want `Esc`/`Close` to keep discarding the
    form (retention remains Tracker-only), so that no cross-screen state leaks.
24. As a Generator overlay user, I want its `Ctrl+R`/`Ctrl+Shift+R` melody
    regeneration untouched, so that this change stays Tracker-only.
25. As a GUI user, I want Help and README updated (new column, `Ctrl+S`
    toggle, single Tracker `Ctrl+R`, `Esc` retention note), so that the
    documentation matches the UI.
26. As a GUI user, I want no change to the API/CLI, song file format, override
    validation, or regeneration semantics, so that existing songs and scripts
    are unaffected.
27. As a GUI user, I want automated tests proving baseline values, seed
    toggle, shortcut behavior, and `Esc` retention, plus a visual check of the
    overlay, so that regressions in the rendered surface are caught.

## Implementation Decisions

- **Baseline computation is derived from existing regeneration baseline
  resolution.** For a pattern with `origin`, baseline params are
  `origin.params` and baseline rows are the origin's `bass_row`/`drums_row`;
  without `origin`, baseline params come from the song generator and rows are
  `Basic`/`Basic`. No new persisted state, no changes to override semantics or
  validation.
- **Baseline layout** for the `default layout` row is the layout regeneration
  would use with no layout override: the stored pattern layout when present,
  otherwise the baseline params layout.
- **Arrangement-slot targets** resolve their baseline from the target slot's
  current source pattern (the pattern the slot references, or the advanced
  pattern id/name after a shared-slot clone). If the target pattern is
  missing/stale, the overlay shows blank baselines without panicking and the
  existing stale-target refusal behavior is unchanged.
- **Baseline values reuse the same display formatting as editable values**
  (library id plus name, transpose `+n`/`-n`, `on`/`off`, row labels, layout
  text, `-` for missing library ids). Blank for non-override rows.
- **Rendering:** one aligned header line above the field rows naming the two
  value columns (`value` over the editable column and `when not overridden`
  over the read-only column, aligned with their columns); the baseline column
  is styled dimmed/secondary; the selected row highlight spans the row as it
  does today. The header is outside the scrollable row list; existing scroll
  behavior and visibility math account for the remaining rows.
- **`Ctrl+S` seed toggle and input-routing precedence:** the "existing seed"
  is `origin.seed` when the pattern has an origin, otherwise the song
  generator seed. If the current `seed` row text differs from that existing
  seed, set the row to the existing seed; if it equals it, clear the row to
  blank. While the Regeneration overlay is active, plain `Ctrl+S` (Control,
  lowercase `s` reported, no Shift) is routed to this overlay toggle before
  the global save action; it must not save, open Save As, or dirty the song.
  Any other save encoding (for example Shift-reported `Ctrl+Shift+S` or
  uppercase `S` with Control) keeps the existing global save/save-as path.
  Other overlay keys are unchanged. Works for Song- and Tracker-origin
  overlays.
- **Tracker key routing and terminal encoding:** the Tracker regenerate
  binding only triggers on plain `Ctrl+R` (Control with lowercase `r` and no
  Shift); `Ctrl+Shift+R` and uppercase `R` with Control are ignored (no
  action, no status), covering terminals that report Ctrl+Shift+R as
  uppercase `R` without the Shift flag. The quick request
  uses the retained form verbatim: explicit retained seed → sent with
  `keep_seed: false`; else the retained `keep_seed` toggle value; retained
  overrides and freeze tokens always included. No retained form → no overrides,
  empty freeze, `keep_seed: false`, no explicit seed (current plain behavior).
- **Retention on close:** unchanged mechanism — only Tracker-origin overlays
  retain on `Esc`/`Close`, and only while the Tracker still holds the original
  pattern; Song-origin overlays discard. Documentation gets the explicit
  "Esc keeps values for Ctrl+R, not resets" wording.
- **No API/operation/request model changes.** Existing `RegeneratePattern`
  payload construction is reused; Generator overlay shortcut path untouched.
- **Documentation scope:** README Tracker keys, Regeneration overlay, and
  global Keys/mouse sections (noting the overlay `Ctrl+S` exception), in-app
  Tracker keys, Regeneration help topic, and global shortcut help entry (and
  any help tests pinned to those strings), plus stale source comments that
  still describe `Ctrl+Shift+R` stored-seed reuse.

## Testing Decisions

- Good tests assert observable behavior at the app-level interaction/render
  seam: keys pressed through the app, then rendered frame text or observable
  song/undo/dirty/status state. They must not assert internal baseline helpers,
  copy counts, or form-internal fields.
- Primary seam: existing app-level TUI regeneration tests (the pattern that
  drives keys with the key-press helpers and asserts frame lines from a
  rendered buffer). Cover:
  - baseline values shown for origin-bearing and origin-less patterns, for
    every override field including layout/rows, and matching display
    formatting;
  - baseline blank on seed, freeze, and action rows; header present; baseline
    still shown on an overridden row; arrangement-slot target baseline and
    blank on a missing/stale target;
  - `Ctrl+S` fills existing seed from origin seed and from song generator seed
    fallback; second `Ctrl+S` clears; typed different seed is replaced first,
    then cleared; works from both Song and Tracker origins; clears stale
    feedback; `Ctrl+S` in the overlay does not save, open Save As, or dirty
    the song;
  - Tracker `Ctrl+R` uses retained explicit seed, retained `keep seed` toggle
    when seed is blank, and retained overrides/freeze; no retained form keeps
    plain new-seed behavior; `Ctrl+Shift+R` (both Control+Shift+`r` and
    Control+uppercase `R` encodings) does not regenerate or change the song;
  - Tracker-origin `Esc`/`Close` retains values without regenerating; Song-page
    `Esc`/`Close` still discards; `Commit regeneration` and preview behavior
    unchanged; Generator overlay shortcuts unchanged.
- Help/documentation seam: existing help overlay/text tests updated to assert
  the new key wording and no advertised Tracker `Ctrl+Shift+R`.
- One PTY/visual check of the real TUI overlay: two aligned columns with
  header, dimmed baseline values, seed toggle visibly updating the row.

## Out of Scope

- Any change to Rust operation/API/CLI contracts, `regenerate_pattern` /
  `regenerate_arrangement_slot` payloads, dry-run/commit output shapes, or the
  Python CLI.
- Any change to the song file format, persisted overrides, or override/
  freeze semantics and validation.
- Retention of forms when the overlay is opened from the Song page.
- The Generator overlay's own `Ctrl+R`/`Ctrl+Shift+R` shortcuts.
- Adding bulk seed-list preview (F4), warning label wording (F5), or dry-run
  top-level warnings (F1) from `findings2.md`.
- Changing preview, commit, stale-target handling, or undo snapshot behavior.

## Further Notes

- Agreed during grilling: Tracker-only retention; `Ctrl+Shift+R` removal is
  acceptable because the overlay can set explicit/keep seed and `Ctrl+S`
  toggles the existing seed.
- Existing in-app Regeneration help topic already mentions retained settings;
  update wording to explicitly cover `Esc` preserving values and the new
  column/`Ctrl+S` toggle.
