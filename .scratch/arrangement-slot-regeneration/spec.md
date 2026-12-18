Status: ready-for-agent

# Arrangement Slot Regeneration and Freeze (R9)

## Problem Statement

Arrangements are bare lists of pool pattern ids: repeated slots share one
concrete pattern, so any variation (a closing drum fill, a reverb variant, a
different drum pattern, transposition or density) either affects every
occurrence or forces manual cloning into the pattern pool. Regeneration is
also all-or-nothing per pattern: `regenerate_pattern` re-rolls the whole bar,
and `rebuild_accompaniment` can only keep melody while re-rolling everything
else. There is no way to keep chosen parts of a previous regeneration
(including hand edits made in the tracker) while re-rolling the rest, and no
way to target one arrangement slot with a different regeneration.

The earlier live-override direction (stored `arrangement_overrides` applied
at compile time) was rejected: it makes the tracker show notes that are not
played, silently discards tracker edits at overridden slots, and adds a
format map, lifecycle shifting, and effective-analysis rules.

The song format is version 1 and must stay unchanged. Tracker edits must
always persist and be what plays for active-layout lanes (inactive layout
lanes remain stored but unplayed). Scripts and agents need a slot-scoped
regeneration that materializes concrete pattern variants without adding hidden
playback state.

## Solution

Keep stored pattern steps and origin as the single source of truth. Turn
"overrides" into **inputs to generation/regeneration only**, shared by two
targets:

1. **Pool target:** extend `regenerate_pattern` with a partial generator
   settings object (`overrides`) and a `freeze` list, in addition to the
   existing seed/keep_seed/dry-run contract. It regenerates the pool pattern
   in place (all arrangement occurrences using it change), copying frozen
   lanes/timing from the current pattern steps and applying the merged params
   in the new origin.
2. **Slot target:** add `regenerate_arrangement_slot {slot, ...}` with the same
   `seed`/`keep_seed`/`dry_run`/`overrides`/`freeze` payload. If the slot's
   pattern is referenced only by that slot, it regenerates in place; if it is
   shared with other slots, the result is materialized as a new pool pattern
   variant (`max id + 1`, name `<source name>*`) and only that slot is
   repointed, leaving the source and other occurrences untouched.

`freeze` can name any subset of lanes (`melody`, `bass`, `sub`, `drums`,
`reverb`), `timing`, and individual channels `1`–`4` (aliases for the four
displayed tracker columns of the source pattern, resolved to their lanes).
Frozen lanes copy their complete stored cells
(note + `tone`/`volume`/`gate`), including tracker edits; frozen `timing`
copies stored per-step `speed`/`meter`/`step`. All other parts regenerate from
the merged params, effective rows, effective layout and effective seed. A
frozen melody is passed as the generator's melody input so regenerated sub
and reverb stay coherent.

No persistent override map is added; song format, arrangement lifecycle ops,
tracker, CLI shaped views, duration reads and `analyze_song` stay as they are.
After regeneration, the result is an ordinary pattern with concrete steps and
origin provenance: tracker/playback/export all read the same stored notes
(compile skips lanes disabled by the effective layout; the tracker displays at
most four lanes, active optionals first and then inactive optionals filling the
remaining columns, omitting lanes beyond four), and tracker edits play wherever
their lane is active.

## User Stories

1. As an existing-song user, I want the song format to stay unchanged version `1` with no new fields, so that existing files and tools are unaffected.
2. As an API agent, I want no live compile-time override substitution, so that active lanes shown in the tracker and pattern views are what plays (layout-disabled stored lanes stay stored but inert, and may be hidden by the tracker's four-lane display).
3. As an API agent, I want tracker edits made before or after regeneration to remain stored in concrete pattern steps and be played for active-layout lanes (inactive-lane edits stay stored).
4. As an API agent, I want `regenerate_pattern` overrides extended from three melody fields to all per-bar generator settings, so that I can re-roll a shared pattern with another bass/drum pattern, layout/reverb, transpose, tones, density or bass quantize.
5. As an API agent, I want existing `regenerate_pattern` payloads with the old three override keys to keep working identically, so that scripts and the GUI are not broken.
6. As an API agent, I want override keys to be a partial object layered over the pattern's stored origin params (or current generator values for origin-less patterns), with omitted keys unchanged, so that I only name what changes.
7. As an API agent, I want row choices as distinct override keys `bass_row`/`drums_row` (`"basic"`/`"final"`), so that choosing a library pattern id (`bass`/`drums`) and choosing its row never collide.
8. As an API agent, I want `overrides.layout` to be a complete legal layout object that replaces the base layout and writes the resulting pattern's layout field, so that reverb/sub/drum lane changes take effect in playback.
9. As an API agent, I want merged params validated with the same ranges, library references and legal-layout rules as the generator, so that invalid overrides reject `validation_failed` naming the field and mutate nothing.
10. As an API agent, I want a `freeze` list of `melody`, `bass`, `sub`, `drums`, `reverb`, and `timing`, so that I can keep chosen parts of the previous pattern/regeneration and re-roll only what I want.
11. As an API agent, I want a frozen lane to copy its complete stored lane cells (note plus `tone`/`volume`/`gate`) from the current pattern steps, so that tracker edits and controls survive regeneration.
12. As an API agent, I want frozen `timing` to copy stored per-step `speed`/`meter`/`step`, while unfrozen timing follows the regeneration pipeline, so that hand-tuned tempo/meter/step overrides can be preserved.
13. As an API agent, I want a frozen melody to feed the engine as melody input for regenerated sub/reverb, so that kept melody and re-rolled accompaniment stay coherent.
14. As an API agent, I want freezing melody on a pattern with no stored melody pitch onsets to fail like rebuild (`no melody` error), so that invalid keeps are explicit.
15. As an API agent, I want frozen lanes to stay stored verbatim even when the new layout disables them (inert in compile; a layout-disabled lane may be hidden by the tracker's four-lane display), so that data is never silently deleted by a layout override.
16. As an API agent, I want the resulting pattern to store the effective seed, merged params, effective rows and carried entry provenance in its origin, so that later regenerations inherit the chosen settings.
17. As an API agent, I want resolved chord spans to follow existing regeneration rules (stored spans, else current generator chord progression entry 0), so that origin-less and hand-made patterns regenerate predictably.
18. As an API agent, I want `regenerate_pattern` seed/keep_seed/explicit-seed conflict/dry-run rules unchanged (`false` = +1, `true` = reuse, explicit seed verbatim, conflict rejects), so that R7 behavior is preserved.
19. As an API agent, I want `regenerate_pattern` dry-run to preview the candidate after freeze merges with the existing result shape and no mutation, so that pool previews remain consistent.
20. As an API agent, I want warnings and candidate statistics computed from the final pattern after frozen lanes are applied, so that preview and commit agree with the actual result.
21. As an API agent, I want a new `regenerate_arrangement_slot {slot, seed?, keep_seed?, dry_run?, overrides?, freeze?}` operation, so that one arrangement occurrence can be regenerated without touching others.
22. As an API agent, I want slot regeneration seeds relative to the source pattern's origin seed (or song generator seed for origin-less patterns), with the same keep_seed/explicit-seed conflict rules, so that repeated calls roll forward deterministically.
23. As an API agent, I want slot regeneration to regenerate the pool pattern in place when it is referenced only by that slot, so that unique patterns do not spawn unnecessary copies.
24. As an API agent, I want slot regeneration to materialize a new pool pattern variant (`max id + 1`, name `<source name>*`) when the pattern is shared with other slots, repointing only the slot, so that other occurrences keep the source untouched.
25. As an API agent, I want a missing/dangling slot pattern to reject `validation_failed`, so that bad state never generates silently.
26. As an API agent, I want slot dry-run to preview `{slot, source_pattern_id, seed, dry_run:true, changed:false, candidate:{melody_onsets, melody_pitches, warnings}}` with no clone, slot change, snapshot, dirty mark, playback stop, marker change, or summary; for a shared source its candidate warnings use the prospective clone identity (`max+1`, `<source name>*`) so they match commit.
27. As an API agent, I want slot commit to return `{slot, pattern_id, source_pattern_id, cloned, name, seed, keep_seed, warnings, summary}` with summary `Regenerated pattern "<name>" at arrangement slot <slot>`, so that I know the resulting pattern and whether a variant was created.
28. As an API agent, I want slot commit to take one undo snapshot, mark dirty, stop affected transport, clear markers and refresh tracker display lanes (later playback/export/duration reads compile the stored steps), so that it behaves like pattern regeneration.
29. As an API agent, I want undo/redo to restore both the pattern pool (removing an appended variant) and the arrangement slot reference together.
30. As an API agent, I want both regeneration ops to be document mutations allowed in `apply_ops` with shared batch snapshot/rollback, so that regeneration edits can be batched atomically.
31. As an API agent, I want generation/validation failures (including missing chord progression, `NoValidBass`, `NoMelody`, bad overrides/freeze) to leave song, pool and arrangement untouched, so that failed calls never partially mutate.
32. As a tracker user, I want tracker grid/step-strip/status BPM, `pattern <id>`, playback, export, duration and `analyze_song` to read concrete stored steps without hidden overrides, so that edits to active-layout lanes match audio (inactive lanes stay stored but unplayed and may be hidden).
33. As a maintainer, I want no new song fields or arrangement lifecycle shifting; existing arrangement ops, `get_song`, `get_song_duration`, `analyze_song`'s provenance-based `drum_fill`, and CLI shaped views/README unchanged.
34. As a maintainer, I want operation references updated for the extended `regenerate_pattern` and new `regenerate_arrangement_slot`, skill arrangement/regeneration guidance updated (slot fill recipe, freeze, pool-growth/clone caveat, tracker edits persist, undo), and the ADR replaced with the generation-time materialization + freeze decision.
35. As an API agent, I want `freeze` to accept integer channel selectors `1`–`4` (mixable with lane/timing strings, zero or more entries) resolved to the source pattern's four displayed tracker lanes, so that I can freeze individual displayed audio channels while re-rolling the rest.

## Implementation Decisions

### Model and format

- Song format stays exactly as today (`format` `"8bit-bgm-rat-song"`, `version`
  `1`); no new song/pattern/arrangement fields. No `arrangement_overrides`
  map and no persisted override recipe anywhere.
- Concrete pattern steps + origin are the single source of truth. No compile,
  tracker, CLI, duration, export or analysis code substitutes overrides at read
  time. Existing arrangement operations keep their current lifecycle behavior
  because there is no map to shift.
- The only persisted effect of regeneration is an ordinary pattern (replaced
  or appended variant) with concrete steps, layout, chord spans and updated
  origin provenance.

### Shared payload: `seed` / `keep_seed` / `dry_run` / `overrides` / `freeze`

- **Seed rules (both ops):** optional `keep_seed` (absent/null = `false`;
  `true` reuses the base seed, `false` uses base + 1 wrapping); optional `seed`
  used verbatim. Base seed = pattern `origin.seed` when the source pattern has
  an origin, else current `song.generator.seed`. Supplying `seed` together with
  a non-null `keep_seed` rejects `validation_failed` naming the conflict.
  Effective seed is stored in the result origin and reported in results.
  `seed` must be an unsigned 64-bit integer; malformed values reject.
- **`overrides`:** optional object or `null` (absent/null/`{}` = no overrides).
  Accepted keys and semantics (partial overlay):
  - generator settings, same names/types/ranges as the generator block:
    `bass` (bass library id), `drums` (drum library id), `bass_quantize`,
    `melo_tone`, `sub_tone`, `melo_lowest_note`, `melo_density`,
    `melo_use16`, `transpose`, and complete `layout` (`{sub, drums, reverb}`
    all three booleans; one of the six legal layouts; no partial merge);
  - row choices: `bass_row` and `drums_row`, each `"basic"` or `"final"`.
  - Baseline params: source pattern `origin.params` when it has an origin,
    else current generator values converted to params. Baseline rows: origin
    `bass_row`/`drums_row` when origin exists, else `basic` for both. Provided
    keys overlay the baseline; omitted keys keep baseline values.
  - Backward compatibility: existing payloads supplying all three old keys
    (`melo_density`, `melo_use16`, `melo_lowest_note`) behave identically;
    those keys are now optional like the rest.
  - Unknown keys, `null` values inside the object, wrong types, missing library
    ids, out-of-range values, illegal layouts and unknown keys inside `layout`
    reject `validation_failed` naming `overrides.<field>`. Excluded keys
    (`seed`, `chord`, `entries`, `preset`, `share_identical`, timing
    `speed`/`meter`/`step`, `bass_final_bar`/`drums_final_bar`) are unknown and
    rejected. No `null` clears inside `overrides`.
  - Merged params are validated before any mutation: existing generator range,
    timing and layout validation plus explicit library-reference checks for
    `bass`, `drums`, `melo_tone`, `sub_tone` (the current regeneration path's
    `validate_params` and `lane_tones` do not check those references). Missing
    library ids reject `validation_failed` naming `overrides.<field>` (or the
    inherited baseline field context) and mutate nothing.
- **`freeze`:** optional array or `null` (absent/null/empty = nothing frozen);
  zero or more entries in any order. Allowed entries:
  - strings `melody`, `bass`, `sub`, `drums`, `reverb`, `timing`;
  - integers `1`–`4`, channel selectors resolved to the lane in that
    four-column display position of the source pattern's current effective
    layout (`pattern.layout.unwrap_or(song.generator.layout)`): `melody`,
    `bass`, active optionals in fixed order `sub`/`drums`/`reverb`, then
    inactive optionals filling to four (same as tracker `display_lanes`).
    Channel 1 is exactly equivalent to `"melody"` (including melody input and
    `NoMelody`), 2 = `bass`, and 3/4 resolve per layout. Channel resolution
    uses the source current effective layout even when `overrides.layout` is
    supplied. A lane selected by channel still freezes its stored cells even
    when inactive in the source effective layout; those cells are inert in
    compile only when that lane is disabled by the resulting effective layout.
  Wrong types (non-integer channels such as `"3"`/`1.0`/booleans), integers
  outside `1`–`4`, unknown tokens (including things like `layout`/`controls`),
  or any duplicate selection after channel-to-lane resolution (e.g. `[1, 1]`,
  `["melody", 1]`, `["sub", 3]` when sub is column 3) reject
  `validation_failed` naming `freeze`.

### Generation and freeze algorithm

- Effective layout: `overrides.layout` when provided; otherwise the existing
  regeneration rule (`pattern.layout.unwrap_or(effective params.layout)`).
  When `overrides.layout` is provided, the resulting pattern's `layout` field
  is set to `Some(overrides.layout)` so compile honors it; otherwise the source
  pattern's `layout` field value is preserved (pool regeneration today keeps
  the pattern's own layout).
- Effective rows = overrides `bass_row`/`drums_row` when provided, else origin
  rows, else `basic`/`basic`.
- Chord spans resolve exactly as existing `regenerate_pattern`: stored pattern
  chord spans when non-empty; otherwise current `song.generator.chord`
  progression's entry 0 spans (stored into the result); origin entry indices
  are carried forward via the existing provenance helper (sorted ascending,
  deduplicated). Missing chord progression or resolution/generation failure is
  a typed `validation_failed` error.
- Run an internal one-bar generation helper equivalent to the existing
  regeneration pipeline with effective params, effective rows, effective
  layout, effective seed, and resolved chord spans, passing layout and rows
  explicitly (not through implicit pattern/layout lookups):
  - If the resolved freeze set includes melody (via `"melody"` or channel 1):
    extract the stored melody pitch values from the
    source steps and pass them as the melody input (same mechanism as
    `rebuild_accompaniment`) so regenerated `sub` and `reverb` derive from the
    frozen melody. If the stored melody has no pitch note (no value ≥ 0), fail
    with the existing `NoMelody` error mapped to `validation_failed`.
  - Otherwise run normal full generation so the new melody feeds sub/reverb.
  - Generated timing overrides use the same comparison between effective
    params timing and current song generator defaults as regeneration.
- After generation, apply freeze merges from the source pattern's current
  stored steps (each pattern has 16 steps):
  - For each frozen lane (`melody`, `bass`, `sub`, `drums`, `reverb`, resolved
    from lane names or channels `1`–`4`), copy
    that lane's complete `LaneStep` cell per step (note + `tone`/`volume`/
    `gate`) verbatim from the source, including tracker/hand edits. Do this
    after generation so frozen lanes overwrite generated cells.
  - When `timing` is frozen, copy each step's `speed`/`meter`/`step` fields
    verbatim from the source, overwriting generated timing; other step fields
    stay generated. When `timing` is not frozen, generated timing stands.
  - Regenerated inactive lanes (effective layout off) stay empty; frozen lanes
    are copied even if the new effective layout disables them (stored verbatim,
    inert in compile, potentially hidden by the tracker's four-lane display).
- Resulting pattern carries: resolved chord spans; effective layout per the
  rule above; steps after freeze; `origin = {seed: effective, params: merged
  effective params (with layout effective), bass_row/drums_row: effective rows,
  entries: source origin entries carried via the existing provenance helper
  (sorted ascending, deduplicated; empty when origin-less)}`.
- Pool and slot regenerations share this algorithm. Warnings and dry-run
  candidate statistics (shared melody stats: stored melody pitch notes count
  and sorted distinct pitches; shipped three-rule melody warnings) are computed
  from the final result **after freeze merges**, using the result pattern's
  identity: source id/name for pool and unique-slot in-place regeneration, and
  prospective `max(existing ids)+1` / `<source name>*` for a shared-slot clone
  (including dry-run previews, so preview warnings match commit).

### `regenerate_pattern` contract (existing op extended)

- Payload keeps existing required `pattern_id`, optional `keep_seed`, `seed`,
  `dry_run`, and now full partial `overrides` + `freeze`.
- Commit replaces the pool pattern in place (all arrangement slots referencing
  it see the new concrete steps), with existing behavior: one undo snapshot,
  dirty mark, playback stop for the regenerated pattern, markers cleared,
  tracker lanes refreshed; result remains
  `{pattern_id, name, seed, keep_seed, warnings, summary}` (plus existing
  behavior for `warnings` now computed after freeze).
- `dry_run:true` remains side-effect free and returns the existing shape
  `{pattern_id, name, seed, dry_run:true, changed:false, candidate:{melody_onsets,
  melody_pitches, warnings}}`, with candidate computed from the final frozen +
  regenerated result.
- `rebuild_pattern` is unchanged.

### `regenerate_arrangement_slot` contract (new op)

- Request: `{slot: <usize>, seed?, keep_seed?, dry_run?, overrides?, freeze?}`
  with the same parsing/validation rules and error fields as above. `slot`
  must be within the current arrangement (`0..arrangement.len()`); unknown
  slot, dangling pattern id, or invalid payload reject `validation_failed`.
- **Target resolution:** look up the source pattern id at `slot`. Count all
  arrangement slots referencing that id:
  - count == 1 → regenerate the source pool pattern **in place** (same id and
    name; result `pattern_id == source_pattern_id`, `cloned: false`);
  - count > 1 → append a new pool pattern variant: `id = max(existing pattern
    ids) + 1`, `name = "<source name>*"` (same suffix convention as
    duplicate-as-pattern), populate the variant from the regeneration algorithm
    with `id`/`name` set, replace only the focused slot's arrangement reference
    with the new id; source pattern, other slots and their audio stay untouched
    (result `pattern_id = new id`, `cloned: true`). Frozen lanes copy from the
    source pattern's stored steps in both cases.
- Commit result:
  `{"slot": 9, "pattern_id": 8, "source_pattern_id": 4, "cloned": true,
  "name": "Am 2*", "seed": 123, "keep_seed": false, "warnings": [...],
  "summary": "Regenerated pattern \"Am 2*\" at arrangement slot 9"}` (exact
  summary format for both in-place and cloned results:
  `Regenerated pattern "<name>" at arrangement slot <slot>`).
- Commit is one atomic document mutation: validate and generate fully first;
  on failure nothing mutates. On success push one undo snapshot, mark dirty,
  stop affected transport (regenerated pattern / repointed slot audio
  changed), clear markers, and refresh tracker display lanes; subsequent
  playback, export and duration reads compile the stored steps (there is no
  cached compiled-playback state). Undo/redo restores the whole song snapshot
  (removing an appended variant and restoring the slot reference together).
  Dry-run has none of these side effects and does not clone or modify the
  slot; for a shared source its candidate warnings use the prospective clone
  identity (`max+1`, `<source name>*`).
- Dry-run result:
  `{"slot": 9, "source_pattern_id": 4, "seed": 123, "dry_run": true,
  "changed": false, "candidate": {"melody_onsets": 6,
  "melody_pitches": [30, 32, 33, 35], "warnings": []}}` (when a warning is
  present its `pattern <id> (<name>): ...` text uses the source identity for
  count == 1 and the prospective clone identity for count > 1, e.g.
  `pattern 8 (Am 2*): melody lane empty`).
- Both regeneration ops are document mutations, allowed in `apply_ops` and
  participating in batch upfront parse and shared snapshot/rollback rules.

### Existing surfaces, validation, and errors

- No changes to song/save/load validation, arrangement lifecycle ops,
  `get_song` document shape, `get_song_duration` (including
  `has_timing_overrides`), `analyze_song` (provenance-based `drum_fill`, no
  override field), tracker visuals, CLI `song`/`pattern`/`library` shaped
  views, or CLI README.
- Tracker edits to a pattern are written to its concrete steps and play for
  every occurrence referencing it where that lane is active under the
  effective layout. Edits to a layout-disabled lane stay stored but are inert in
  compile, and the tracker's four-lane display may hide such a lane. To isolate
  one occurrence, use `regenerate_arrangement_slot` (which clones a shared
  source) or the existing duplicate-slot ops. Regenerating later overwrites
  non-frozen lanes with generated content; freeze copies chosen current cells
  (including edits) into the result.
- Validation/generation errors reject `validation_failed` naming the relevant
  field/slot (or existing generator error wording) and leave all state
  untouched; no partial snapshots/dirty marks.

### Operation docs, skill, ADR

- Operation reference: update `regenerate_pattern` description/example for
  full partial `overrides` (including `bass_row`/`drums_row`, complete
  `layout`), `freeze` (lane/timing strings plus integer channel selectors
  `1`–`4` resolved from the source pattern's display lanes, with invalid and
  duplicate-alias rejection), and post-freeze dry-run/warnings; add
  `regenerate_arrangement_slot` with request and commit/dry-run response
  examples (exact summary format, dry-run prospective clone identity warnings)
  and the in-place vs clone rule. Update operation inventory/drift tests.
- Skill (`bgmrat-api`): arrangement/regeneration guidance teaches
  `regenerate_arrangement_slot` for per-occurrence variation (e.g. closing
  slot drum fill via row choice/overrides) instead of duplicating a pattern
  manually; documents `freeze` (lanes + channel selectors `1`–`4` + timing),
  tracker edits persist,
  shared-source clone naming/pool growth, in-place unique behavior, row/param
  overrides baseline, and undo/redo.
- CLI README: no override/regeneration output change; keep it untouched.
- ADR: replace the drafted live-override-map ADR with the accepted decision:
  generation-time materialization + freeze, no persisted override map, format
  stays v1 (records rejected alternatives: compile-time overrides and
  object-shaped slots/format v2).
- No GUI change (frozen); existing GUI regenerate triggers remain compatible
  because the new payload fields are optional; no new GUI surface for the slot
  op.

### Module boundaries and line ceilings

- As in prior waves, operation/API source files touched by this spec may grow
  to 600 lines (explicit exception to the usual 400-line ceiling), preferring
  compact plumbing arms; new behaviour belonging to a new concern goes in a
  focused module rather than growing unrelated files.
- The work spans distinct seams — generator/one-bar freeze-and-regenerate
  algorithm, shared override payload parsing/validation, operation dispatch and
  slot materialization, references/skill/ADR — and ticket slicing should
  follow them rather than bundling everything into one ticket.

## Testing Decisions

- Tests assert observable behavior through existing seams only — Rust
  generator/one-bar, operation parse/execute/reference, storage/regression, and
  existing Python CLI suites; no new seams, no live network, no fixed ports, no
  source-text assertions. Expected values are hand-written constants, never
  computed by calling code under test. Use temporary dirs/fixtures as existing
  tests do.
- **Generator/one-bar freeze tests cover:** each frozen lane copies complete
  stored `LaneStep` cells (note + controls) including hand edits; non-frozen
  lanes regenerate; channel selectors `1`–`4` resolve via the source pattern's
  display lanes and behave identically to their lane names (channel 1 melody
  input/`NoMelody`, source layout resolution unaffected by `overrides.layout`,
  inactive displayed lane frozen stored, inert only when the resulting
  effective layout disables it); frozen `melody` feeds regenerated
  `sub`/`reverb` (and freezing melody with no stored melody pitches returns
  `NoMelody`);
  frozen `timing` copies stored per-step `speed`/`meter`/`step` while unfrozen
  timing comes from generation; `overrides.layout` sets result
  `layout: Some(...)` and beats an existing `pattern.layout`, while omitted
  layout preserves the source pattern layout; `bass_row`/`drums_row` overrides
  update effective rendered lanes and result origin rows; merged params, seed
  and entries provenance land in origin; verbatim seed deterministic;
  frozen lane stays stored but inert when new layout disables it; final
  warnings/candidate stats computed after freeze; resolved spans vs fallback
  current generator chord entry; invalid overrides/layout/refs produce typed
  failures before generation.
- **Pool operation tests cover:** partial `overrides` parsing (all generator
  fields, row choices, complete layout, backward-compatible old 3-key payload,
  absent/null/empty, unknown/excluded keys, null-inside values, wrong types,
  ranges/refs/layout rejection including missing `bass`/`drums`/`melo_tone`/
  `sub_tone` library ids rejected naming `overrides.<field>` before
  generation); `freeze` parsing (lane/timing strings, integer channels `1`–`4`,
  mixed entries, absent/null/empty, non-array, wrong element types,
  non-`1`–`4` integers, unknown tokens, literal and alias duplicates after
  channel-to-lane resolution, channel resolution from source effective layout
  unaffected by `overrides.layout`);
  existing seed/keep_seed/explicit conflict rules and errors; dry-run no
  mutation + candidate after freeze + unchanged shape + warnings match commit;
  commit origin/rows/layout/warnings, playback stop/dirty/snapshot/markers/
  tracker refresh as shipped; failure paths mutate nothing; reference
  description and inventory drift.
- **Slot operation tests cover:** parse slot range/dangling pattern and shared
  payload validation; unique-reference in-place regeneration (same id/name,
  pool length unchanged, slot ref unchanged, `cloned:false`); shared-reference
  clone (new id `max+1`, `<source name>*`, pool appended, only target slot
  repointed, source/other slots and their steps unchanged, `cloned:true`,
  frozen lanes copied from source); dry-run no clone/slot/snapshot/dirty/
  playback/marker/summary changes, candidate after freeze, and shared-clone
  candidate warnings using the prospective id/name matching commit warnings;
  commit one snapshot, dirty, playback stop, markers clear, tracker display
  lane refresh; undo/redo restores pool and arrangement; `apply_ops` accepts
  the op and shares batch snapshot/rollback; exact summary format
  (`Regenerated pattern "<name>" at arrangement slot <slot>`) and reference
  inventory.
- **Regression tests cover:** existing song save/load canonical round-trip and
  format version unchanged; existing arrangement ops lifecycle unchanged;
  existing `analyze_song` (`drum_fill` provenance) and duration
  (`has_timing_overrides` stored rule) suites unchanged; no new song fields.
- **Python CLI suites:** no CLI code or README changes; run the unchanged
  suites to prove no regression; no new CLI goldens.
- **Docs checks:** operation reference inventory/drift tests cover updated
  `regenerate_pattern` and new `regenerate_arrangement_slot`; skill arrangement/
  regeneration guidance reviewed; new ADR present and old draft removed. No
  standalone C6 whole-view sweep.
- Rust checks: `cargo fmt --check`, full `cargo test`; Python CLI suites
  (`python -B` over the CLI test modules; explicit file list if shell
  globbing differs).

## Out of Scope

- The earlier live-override-map design: persisted `arrangement_overrides`,
  `set_arrangement_slot_override`, compile-time row/render substitution,
  override lifecycle key shifting, effective `drum_fill`, duration
  `has_timing_overrides` changes, `song` CLI `overrides:` line, and CLI README
  override docs (all rejected; no trace left after rewrite).
- Object-shaped arrangement slots / song format v2 / migration tooling.
- A persisted per-slot or per-pattern override recipe map; overrides exist only
  as operation inputs and then as the resulting pattern's origin params.
- Freeze tokens for layout, controls, chord spans, seed, or song-level
  properties (controls travel with a frozen lane; layout comes from effective
  params/overrides). Channel selectors `1`–`4` select lanes only; `timing`
  stays a string token.
- GUI editing surface for slot regeneration (GUI frozen; existing GUI
  regenerate remains compatible; API/operation only for the new op).
- Tracker UI changes (tracker already displays concrete stored steps, which
  are now always the played truth).
- Changing `rebuild_pattern`, `analyze_song`, `get_song_duration`,
  `get_song`, arrangement lifecycle ops, or CLI shaped views.
- Per-slot different payload schemas; both ops share the same grammar.

## Further Notes

- Grilling settled Q1–Q9: no persisted map/live substitution; both pool and
  slot targets with one shared payload; freeze lanes + timing; channel
  selectors `1`–`4` are 1-based source tracker display columns, mixable in the
  same `freeze` array (zero or more entries, layout overrides do not renumber
  channels, alias duplicates reject); partial
  overrides baseline origin/current generator with distinct row keys;
  seed/dry-run rules preserved with post-freeze candidates; slot in-place vs
  clone materialization and result shape; generation/provenance rules; no
  changes to format/surfaces/docs beyond references/skill/ADR; existing test
  seams only.
- The clone rule (`count > 1` → new variant `<name>*`) is what preserves the
  closing-fill payoff while keeping every tracker edit concrete and editable;
  unique-reference slots avoid pool churn by regenerating in place.
- All persistent per-occurrence variations live in the pool as concrete
  patterns; arrangement slots reference ids only. Arrangement-owned variant
  content and persistent per-slot recipe maps were rejected: they would reopen
  tracker/CLI/analysis instance editing and schema changes, contradicting
  tracker truth and the frozen GUI.
- Frozen lanes are stored verbatim even when a layout override disables them,
  so no user data is lost; they may be inaudible until the layout is changed
  back or the lane is regenerated unfrozen.
- No repo glossary file exists; domain guidance lives in the agent docs. This
  is the first ADR in the documentation tree's ADR directory.
