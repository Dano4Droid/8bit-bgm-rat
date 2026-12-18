# ADR 0001: Generation-time slot regeneration with freeze (no persisted overrides)

- **Status:** Accepted
- **Date:** 2026-12-17

## Context

A song's arrangement is an ordered list of pattern ids. Repeating a pattern
plays identically every time, so final-row fills, layout/reverb variants,
instrument-pattern choices, transposition or density cannot differ per
occurrence without cloning into the pattern pool. Regeneration was also
all-or-nothing per pattern: no way to keep chosen parts of a previous
regeneration (including hand edits) while re-rolling the rest.

An earlier draft added a persisted `arrangement_overrides` map applied live at
compile time (row pins, per-slot render overlays). That was rejected because
it made the tracker show stored pattern notes that were not the played notes,
silently ignored tracker edits at overridden slots, and added a format map
with lifecycle/effective-analysis complexity. The song format is version 1
and must stay unchanged; tracker edits must persist and play for active-layout
lanes (layout-disabled stored lanes remain stored but inert).

Object-shaped arrangement slots / format v2 would require migration tooling for
all existing songs and tests, and still would not address regeneration/freeze
workflow.

## Decision

- Keep stored pattern steps + `origin` as the single source of truth. Add no
  new song fields; version stays `1`; no persistent override map or recipe.
- "Overrides" are generation/regeneration inputs only, shared by two targets:
  - Extend `regenerate_pattern` with a partial `overrides` object (all per-bar
    generator settings plus distinct `bass_row`/`drums_row`, baseline origin
    params or current generator) and a `freeze` token list, preserving the
    existing seed/keep_seed/explicit-seed/dry-run contract and old 3-key
    backward compatibility. It regenerates the pool pattern in place.
  - Add `regenerate_arrangement_slot` with the same payload. If the slot's
    pattern is referenced by only that slot, regenerate it in place; if shared
    with other slots, append a concrete pool variant (`max id + 1`, name
  `<source name>*`) and repoint only that slot, leaving source and other
  occurrences untouched. All persistent per-occurrence variations live in the
  pool as concrete patterns; arrangement slots hold ids only (arrangement-owned
  variant content and per-slot recipe maps were rejected).
- `freeze` takes zero or more lane/timing names (`melody`, `bass`, `sub`,
  `drums`, `reverb`, `timing`) or channel selectors `1`–`4` (1-based tracker
  display columns of the source pattern's current effective layout, mixable in
  the same array; channel 1 is melody; layout overrides do not renumber
  channels; alias duplicates reject). Frozen lanes copy complete stored lane
  cells (note + tone/volume/gate, including tracker edits); frozen timing
  copies stored per-step
  speed/meter/step. Non-frozen parts regenerate from merged params, effective
  rows/layout/seed. Frozen melody is passed as engine melody input for
  regenerated sub/reverb. Results store effective seed, merged params, effective
  rows and carried entries in `origin`; warnings/dry-run candidates are computed
  after freeze merges.
- After regeneration, results are ordinary concrete patterns. Tracker grid,
  playback, export, duration, `analyze_song` and CLI views read stored steps; no
  hidden substitution; tracker edits play for active-layout lanes (inactive
  lanes stay stored but unplayed and may be hidden by the tracker display).
- Full payload, validation, layout/rows precedence, dry-run shapes, side
  effects, docs and test rules are in the feature spec
  `.scratch/arrangement-slot-regeneration/spec.md`.

## Consequences

- Format compatibility and all existing surfaces/lifecycle stay unchanged; no
  validation migration or override key shifting.
- Per-occurrence variation is concrete: shared patterns clone into a new pool
  variant when a slot regenerates (pool can grow, names get `*` suffix);
  unique-reference slots regenerate in place with no churn.
- Tracker edits persist and play for active-layout lanes (layout-disabled
  lanes stay stored but inert and may be hidden by the tracker's four-lane
  display); later regeneration overwrites non-frozen lanes, while freeze copies
  chosen stored cells (including edits) and timing into the result.
- Frozen lanes are kept verbatim even if a new layout disables them (stored,
  inert in compile, potentially hidden by the tracker's display).
- `overrides.layout` sets the resulting pattern's layout field; without it the
  existing regeneration layout rule is preserved.
- GUI surface: the Song page's Regeneration overlay now exposes these same
  pattern and arrangement-slot regeneration operations with seed/keep-seed,
  partial overrides, freeze toggles and dry-run preview. Shared-source slots
  still clone a concrete pool variant and unique-reference slots regenerate
  in place; no override map, recipe or other new field is persisted. The song
  format stays version 1 and the API/CLI contract is unchanged.
- The prior live-override-map ADR/spec draft is discarded; this ADR is the
  first accepted ADR in the repository.
