Status: ready-for-agent

# Rust API Operations Waves: Duration, Warnings, Chord Mask, Generator Update, Undo/Redo

## Problem Statement

An agent driving BGMrat through the localhost operation API (the Chat tab
workflow, via the shipped Python CLI and the `bgmrat-api` skill) can mutate a
song but repeatedly has to work around missing reads and missing operations:

- There is no way to learn a song's BPM or length without deriving the tempo
  formula from examples — or mutating tempo with the BPM-cycle operation, which
  also clears the stored generator preset, so the measurement disturbs the
  song. Duration must be hand-derived from raw speed, which silently breaks
  under per-step timing overrides and play-range subsets.
- A generated song with a degenerate melody lane (empty, one pitch, or nearly
  empty) looks successful: generation results report only counts. The empty
  lane is found only by fetching every pattern and auditing grids by hand.
- Building a custom chord progression takes one operation per mask cell
  (dozens of calls, dozens of undo snapshots, non-atomically), because library
  entries can only be edited cell-by-cell, even though pattern chord spans
  already accept a whole mask.
- Changing one generator field (tempo, progression) means fetching the whole
  generator block, editing it, and resending it — risking stale fields — where
  sibling library objects (presets, tones) already support partial updates.
- Re-rolling a pattern is a one-way gamble: regeneration advances the seed
  irreversibly and there is no API undo, even though the GUI has snapshot-based
  undo/redo that API callers cannot reach. Experiments that would be safe to
  try by hand are unsafe to try through the API.

## Solution

Five Rust API changes, implemented as sequential waves in dependency order
(R1 → R2-warnings → R3 → R8 → R6), because they share operation plumbing and
must not be edited concurrently in one tree. Each wave lands with its tests,
its operation-reference entries, and the consequent CLI and skill updates named
below. The GUI is unchanged: no new screens, dialogs, shortcuts, or behaviour
changes for hand use of the app; all new surface is API/CLI/skill only.

1. **Derived tempo/duration reads (R1).** A new read reports song-default BPM
   and the actual compiled length of the configured play range, measured by
   the compiler itself; the existing generator read gains a top-level `bpm`.
2. **Generation warnings (R2 slice).** `generate_song` and
   `regenerate_pattern` results gain an always-present `warnings` array
   flagging empty, single-pitch, and sparse melody lanes.
3. **Whole-mask chord entry edit — `set_chord_entry_mask` (R3).** One operation
   replaces a library chord entry's entire mask atomically, with the same
   locking/validation conventions as the existing per-cell role operation.
4. **Partial generator update — `update_generator` (R8).** One operation
   updates only the generator fields present in the payload, validating the
   whole request before applying anything.
5. **API undo/redo (R6).** `undo` and `redo` operations over the existing
   whole-song snapshot stacks, with explicit refusals where the GUI is silent.

Consequent non-Rust work is in scope as follow-on tickets sequenced after
their Rust wave: the CLI generator view shows BPM once the generator read
carries it; the skill's interim duration recipe is replaced by the duration
read; the chord-mask cookbook, post-generation audit, and related skill
guidance are updated per wave; and a small Python test-completion ticket pins
already-shipped CLI edge cases.

## User Stories

1. As an API agent, I want `get_song_duration` to report BPM, speed, meter, step denominator, and seconds-per-bar for the song defaults, so that I never derive tempo from examples.
2. As an API agent, I want `estimated_seconds` to be the compiled length of exactly the configured play range, so that timing overrides and range subsets are measured as they will play.
3. As an API agent, I want the duration read to echo `play_start`, `play_end`, `play_range_bars`, and `looping`, so that I can tell which slice was measured.
4. As an API agent, I want `has_timing_overrides` to tell me when any pattern inside the play range carries a speed or step override, so that I know when the theoretical per-bar figure diverges from the actual estimate.
5. As an API agent, I want an empty arrangement to answer as an error rather than a zero-length result, so that "no song to measure" is never mistaken for a real measurement.
6. As an API agent, I want an uncompilable song to answer as an error naming the compile failure, so that no fabricated duration is ever reported.
7. As an API agent, I want `get_song_generator` to carry a top-level `bpm` beside the unchanged generator block, so that I can read BPM without disturbing a block I may send back to generation.
8. As an API agent, I want both duration reads side-effect free (no snapshot, no dirty marking, no summary), so that measuring a song never changes it.
9. As a CLI user, I want `generator` output to show speed with its BPM (e.g. `speed = 240 (120 BPM)`), so that tempo is readable without mental arithmetic.
10. As an API agent, I want `generate_song` results to include `warnings` naming each pattern with an empty melody lane, so that degenerate generation is visible immediately.
11. As an API agent, I want single-pitch and sparse melody lanes flagged by the same warnings field, with at most one melody warning per pattern, so that the signal stays readable.
12. As an API agent, I want `regenerate_pattern` results to carry warnings scoped to the regenerated pattern only, so that a re-roll tells me at once whether it fixed the lane.
13. As an API agent, I want a clean generation to return an empty warnings array rather than omitting the key, so that result consumers can rely on one shape.
14. As an API agent, I want warnings to never fail generation, so that a warning is information, not a new way for generation to break.
15. As an API agent, I want to set a whole chord-entry mask in one call, so that building a progression takes one operation per entry instead of one per differing cell.
16. As an API agent, I want a mask edit to be validated whole (parse shape plus required/tone presence) and applied atomically with one undo snapshot, so that no legal-but-broken intermediate state is ever committed.
17. As an API agent, I want a mask that strands an entry's explicit base to be refused unchanged rather than silently rewriting the base, so that harmony I did not ask to change is never changed.
18. As an API agent, I want repeat entries and locked-pool edits refused with the same errors the per-cell operation already produces, so that all chord-entry editing has one lock and validation story.
19. As an API agent, I want submitting an identical mask to be a reported no-op (`changed: false`, no snapshot, no dirty), so that retries are safe and free.
20. As an API agent, I want to update generator fields by naming only the fields I mean, so that tempo or progression changes cannot clobber fields I never fetched.
21. As an API agent, I want an invalid field anywhere in an update to reject the whole call with the field named, so that partial application can never leak through.
22. As an API agent, I want `preset` in a generator update to be triple-state (absent keeps, null clears, value sets), and other fields present not to auto-clear it, so that the payload means exactly what it says.
23. As an API agent, I want an empty or all-identical generator update to return the full resulting block with `changed: false` and no snapshot, so that no-op updates are detectable and harmless.
24. As an API agent, I want `undo` after my own mutation (e.g. a bad regeneration) to restore the exact prior document, so that experiments through the API are reversible like GUI experiments.
25. As an API agent, I want `redo` to reapply what I just undid, and a new mutation after an undo to clear redo exactly as the GUI does, so that stack behaviour never diverges between surfaces.
26. As an API agent, I want undo/redo on an empty stack or during playback to refuse explicitly, so that a success envelope never disguises a no-op.
27. As an API agent, I want API undo/redo to record no chat-history entry, so that the bound song's conversation transcript is not polluted with meta-entries the GUI never writes.
28. As a skill-guided agent, I want the skill's duration section to teach the duration read instead of the interim speed table, so that guidance and API never contradict each other after R1 lands.
29. As a skill-guided agent, I want the audit checklist to consume generation warnings (and undo, once it exists), so that the mandatory pre-arrangement audit gets shorter without getting weaker.
30. As a maintainer, I want generator validation shared by generation and partial update in one module, so that the range rules cannot drift between the two paths.
31. As a maintainer, I want every new operation covered by the generated-reference cross-checks, so that a missing parse, dispatch, or reference entry fails tests instead of shipping silently.

## Implementation Decisions

- **Sequencing and shared plumbing.** Waves land one at a time in the order
  R1 → R2-warnings → R3 → R8 → R6. All five touch the shared operation
  plumbing (request variant, classification/name, dispatch, output, summary,
  parse, result encoding, reference entry, name inventories); parallel
  same-tree edits to those files conflict, so each wave completes (tests
  green) before the next starts. No semantic coupling exists between waves
  beyond this plumbing; the order is dependency/risk order, not priority.
- **Additive only; no format change.** No song/library file-format or schema
  change. Existing operation results keep every current key and value; new
  surface is additive (new ops, plus `bpm` beside the generator block and
  `warnings` on two results).
- **GUI unchanged.** No GUI screens, dialogs, shortcuts, or handler behaviour
  change. New library write ops (R3, R8) are Fresh-mode API/library operations
  with no GUI variant; undo/redo are App-family operations. The GUI duration
  display that could later reuse R1 is out of scope.
- **Line-ceiling exception.** Wave-touched operations/API source files may
  grow to 600 lines under this spec (an explicit exception to the usual
  400-line ceiling), with compact plumbing arms preferred; the one structural
  extraction below (`generator_validation`) is still done because two callers
  share it, not for line count alone.

### Wave R1 — derived tempo/duration reads

- New flat read result (no nested play-range object; that sketch from
  exploration is superseded): integer `bpm`, `speed`, `play_start`,
  `play_end`, `play_range_bars`; song-default `meter` and `step`;
  float `seconds_per_bar` and `estimated_seconds`; boolean `looping` and
  `has_timing_overrides`.
- `estimated_seconds` is measured from the compiler's own slot tick offsets
  over the play range, divided by the single tick-rate constant (its
  visibility widened to crate level — widening the constant alone is not
  enough while its module path stays private to the audio module; no second
  hardcoded copy). Hand-walking
  per-step overrides in the operation layer is rejected: it would duplicate
  the compiler's note-length and fractional-carry rules and drift from
  playback. The whole song is compiled; a compile failure anywhere answers
  `validation_failed` naming the failure, with no partial estimate.
- `seconds_per_bar` is the theoretical song-default figure
  (16 steps × speed ÷ (120 × step denominator)), independent of overrides and
  of meter — the compiler's timing never reads meter. `bpm` is truncating
  checked `28800 / speed` over the song-default speed (0 for a zero speed,
  mirroring the existing derivation). `play_range_bars` is
  `play_end − play_start + 1` (inclusive range); `meter` serializes as
  `{num, den}`.
- `has_timing_overrides` is true iff any step of any pattern referenced inside
  the play range carries a non-empty speed or step-denominator override;
  meter overrides are excluded because they cannot affect duration.
- Guard order: no open song → `not_found`; empty arrangement →
  `validation_failed` ("the arrangement has no slots", never 0.0); inconsistent play range →
  `validation_failed`, checked before any offset indexing. Both R1 reads are
  side-effect free (no snapshot, dirty, or summary). Floats are returned raw;
  display rounding belongs to later CLI/GUI work.
- The generator read gains `bpm` as a top-level sibling of the generator
  block, computed from song-default speed alone (no compile), leaving the
  serialized generator object byte-identical and round-trippable.

### Wave R2-warnings — generation warnings slice

- `generate_song` and `regenerate_pattern` results always carry `warnings`
  (possibly empty). Each generated pattern contributes at most one melody
  warning, in generated order, with precedence empty > single-pitch > sparse,
  using exactly these templates: zero onsets →
  `pattern <id> (<name>): melody lane empty`; one or more onsets all at one
  pitch → `pattern <id> (<name>): single-pitch melody`; 2–3 onsets spanning
  at least two pitches → `pattern <id> (<name>): sparse melody (<n> onsets)`.
  These exact strings are the contract for later analysis work to reuse.
- Onsets are stored melody-lane pitches over the pattern's steps (holds and
  rests are not onsets). Warnings are computed inside the two generator
  operations from the patterns just generated, before they are committed —
  never in the CLI or the result encoder. A warning never fails the
  operation: commit, single snapshot, dirty marking, and chat summaries are
  exactly as today. No request shape changes.

### Wave R3 — whole-mask chord entry edit (`set_chord_entry_mask`)

- Payload is `{"id": <progression-id>, "index": <entry-index>, "notes":
  "<12-digit mask>"}` — the mask field name mirrors the span operation;
  result is `{changed, summary}` with the summary naming the entry. This
  replaces 4–7 per-cell calls with one call and one snapshot.
- Refusal order mirrors the per-cell role operation, with one explicit
  exception: a malformed mask is rejected at mask parse (exactly 12 cells,
  digits 0/1/2/3/9) in the parse layer, before the lock check, following the
  span precedent — so a locked pool with a malformed mask answers the parse
  error. Otherwise: locked-pool refusal first (all chord edits are refused
  while the pattern pool is non-empty), then id/index validity, repeat-entry
  refusal, then library validation.
- Library validation requires at least one required/tone cell. There is
  explicitly **no** root-required rule and multi-root masks are legal; any
  earlier "root/third/fifth must be present" sketch is superseded.
- Base policy: the payload carries no base. If the entry has an explicit base
  the new mask cannot fit, the call rejects and changes nothing — the base is
  never silently cleared or rewritten. Repeat entries (no mask) are refused
  with the role operation's existing message. An identical mask returns
  `changed: false` with no snapshot and no dirty marking.
- Fresh-mode only; no GUI variant. CLI passthrough needs no change.

### Wave R8 — partial generator update (`update_generator`)

- Absent field = unchanged, for every field. Result is exactly
  `{generator: <full resulting block>, changed, summary}`, with `summary`
  meaningful only when `changed` (the block nested under the `generator` key,
  mirroring the preset-update result shape and the generator read).
  Empty and all-identical payloads are `changed: false` no-ops (full block
  returned, no snapshot, no dirty).
- Field rules: `preset` triple-state (absent keeps, null clears, value sets
  and must exist); null on any non-preset field means unchanged (following
  the existing optional-field precedent — only `preset` null clears, via the
  triple-state helper); present non-preset fields do **not** auto-clear `preset`
  in this API — the payload means exactly what it says, unlike the GUI form.
  `seed` any u64; `bars` 1–256; `speed` one of the 8 song speeds; `meter` and
  `layout` whole objects only (partial meter rejected; only the 6 legal
  layouts accepted); `step` one of the allowed denominators; `chord`, `bass`,
  `drums`, `melo_tone`, `sub_tone` must exist in the library; numeric ranges
  for `bass_quantize` (12–15), final bars (0–256), `melo_lowest_note`
  (28–33), `melo_density` (one of 0/2/4), `transpose` (−5–6); booleans must
  be booleans.
- Validate-before-mutate: any field error rejects the whole call, applies
  nothing, and names the offending field. On change: exactly one snapshot,
  then the swap, mirroring the preset/tone update operations.
- **Shared validation module (new).** The generator range rules move verbatim
  into a new shared generator-validation module in the operations layer, also
  owning the new library-id existence check. Both the existing generation
  paths and the new partial-update apply function reference it, so range
  rules cannot drift between generation and update. `bars` is checked on the
  update path against the merged generator block (the shared range rules
  operate on parameters that carry neither `bars` nor `seed`; the module may
  own a separate block-level check for it). Existing generation
  behaviour/wording is unchanged by the move; the id-existence check applies
  on the update path (generation keeps its current rejection behaviour).
  The apply function itself lives beside the preset/tone update operations,
  following their clone → set → compare → one-snapshot → swap shape.
- Fresh-mode only; no GUI variant. CLI passthrough unchanged.

### Wave R6 — API undo/redo

- New `undo`/`redo` operations with the uniform empty-object payload
  contract (object required, fields ignored). Success results are exactly
  `{changed: true, summary: <literal>}` — "Undid last operation" /
  "Redid operation" — because snapshot stacks carry no labels; a label stack
  is explicitly future work.
- Refusals are explicit `validation_failed` with nothing changed: empty stack
  ("nothing to undo" / "nothing to redo") and playback running. Guards run in
  the operation layer **before** delegating to the GUI undo/redo methods, so
  a refused API call has zero side effects — deliberately diverging from the
  GUI path, which clears tracker spans before either check; its playing
  refusal is then silent and its empty-stack refusal sets a status text.
  GUI Ctrl+Z/Ctrl+Y behaviour, status texts, and quirks are unchanged.
- Placement: App family (the empty-payload playback precedents), with the
  handler in a new small undo-operations module owning the guards and
  delegation — not the no-dirty read module, and not the GUI undo module
  itself (which stays untouched).
- Classification is DocumentMutation (whole-document restore, always dirty —
  no clean-origin tracking in this spec) with a `None` output summary, which
  is the mechanism that keeps API undo/redo out of chat-history recording,
  extending the GUI's pinned exclusion. Result summaries are encoder
  literals, decoupled from operation summaries. No confirmation flag; redo
  invalidation on new mutation and the snapshot cap are inherited unchanged.
  Undo steps over the last *snapshot-producing* operation; existing
  no-snapshot carve-outs are neither audited nor changed here.

### CLI consequences (sequenced after their Rust wave)

- **After R1:** the CLI `generator` view shows BPM beside speed, read from
  the additive field in its existing single generator call. The `song` view
  deliberately does **not** gain BPM/duration: displaying them there would
  need a second call and break the CLI's one-op-per-read invariant; duration
  stays available via the generic `op` passthrough. A duration/BPM golden
  test lands with this wave in the existing Python test harness.
- **Test-completion ticket (anytime, disjoint):** pin five already-shipped
  CLI behaviours the review found untested — multi-root mask last-cell root
  rule, repeat-parenthetical omission cases, mask-without-root fallback,
  empty chord-name rendering, and `--json` success through library filters.
  Tests only unless a case exposes a bug, in which case the fix is in scope.
- CLI documentation mirrors each CLI change in the same ticket. No CLI
  protocol changes: new operations flow through the generic passthrough, and
  warnings/`bpm` ride existing result printing.

### Skill consequences (one guidance patch per wave)

- The generated operation reference auto-absorbs every new operation; the
  skill needs no per-operation reference sections. Guidance patches only:
  R1 replaces the interim duration table/recipe with the duration read and
  generator `bpm` (the derivation workaround is deleted once landed);
  R2-warnings teaches the audit checklist to consume `warnings` while keeping
  the manual audit as backstop; R3 makes the whole-mask call the cookbook's
  primary recipe (demoting the per-cell diff workflow, with base-fit/repeat/
  locked-pool refusals stated — and no root-required claim); R8 adds a few
  lines on partial updates; R6 removes the "no API undo" caveat from the
  audit/regeneration guidance and states undo's explicit refusals.

## Testing Decisions

- A good test asserts observable behaviour through public seams only:
  operation outputs and resulting app state at the existing operation-execute
  seam, encoded JSON and reference cross-checks at the existing API seam, and
  full CLI stdout/exit codes through the existing Python fake-transport
  harness. No new test architecture, no live network, no fixed ports, no
  source-text assertions. Expected durations are hand-computed tick totals,
  never recomputed by calling the compiler in the test; expected warning
  strings and result shapes are contracts and are asserted verbatim.
- Prior art to mirror: the recent additive-read operation tests (execute-seam
  state assertions incl. side-effect freedom, HTTP-seam encoding, reference
  inventories), the library/generator operation tests (lock order, refusal
  shapes, one-snapshot assertions), the pinned chat-summary exclusion test
  for GUI undo/redo (extended to the API path), and the Python CLI suites'
  fake-transport golden tests.
- Per wave: operations/API tests for behaviour, refusal order, snapshot and
  dirty accounting, and inventory/reference updates; the full Rust suite and
  formatter check green before the next wave starts. CLI-affecting tickets
  additionally run the full Python suite. Existing pinned assertions that a
  wave legitimately changes (result shapes gain additive keys; CLI goldens
  gain lines) are updated to the new contract in the same wave.

## Out of Scope

- R4 bulk chord-progression creation, R2-full `analyze_song` diagnostics
  (incl. chord-symbol decoding and loop-seam analysis), R7 regeneration
  seed/dry-run preview, R5 batch operations with rollback, and R9 slot-level
  variation. Each is a follow-on spec, sequenced in Further Notes; none is
  designed here beyond being named.
- Any GUI work: transport-bar duration/BPM display, GUI variants for the new
  write operations, warnings display, or changes to existing GUI behaviour
  (including undo/redo status texts and their playing-refusal side effect).
- Warnings on `generate_pattern` / `rebuild_pattern` (the slice covers
  whole-song generation and single-pattern regeneration only).
- CLI `song`-view duration (rejected above to preserve one-op-per-read), a
  CLI `analyze`/`duration` shaped read beyond the generic passthrough, and
  display rounding of seconds in the API.
- Labelled undo snapshots, clean-origin dirty tracking, multi-step or
  selective undo, and any audit of which existing operations take snapshots.
- Song/library file-format changes of any kind.
- The recommendations doc's 10-step live-app replay as an acceptance gate
  for this spec (see Further Notes).

## Further Notes

- **Acceptance.** This spec is done when all five Rust waves and their
  consequent CLI/skill tickets are merged, each wave's tests green
  (`cargo test`, formatter check, Python suite where CLI is touched) and
  reference inventories updated. The 10-step live replay from the
  recommendations document is deferred follow-on verification: it needs R4
  (≤2-op progression creation), R7 (dry-run candidates), and full R2 analysis
  (concentrated-onsets findings), all out of scope here.
- **Follow-on order.** R4 spec after R3 lands (its validator is the
  groundwork); R2-full spec after R1 (reusing the warnings strings and
  precedence pinned here, and reconciling the sparse threshold with the
  skill checklist); R7 after R2-full stats exist; R5 spec after R6 (rollback
  needs the snapshot design); R9 only after a human file-format decision
  (parallel overrides map vs format migration) — not vibe/implementable work
  until that decision exists.
- **Supersession.** This umbrella spec supersedes the earlier per-feature
  specs/tickets for derived tempo/duration, undo/redo ops, chord-entry mask,
  update-generator, and generation warnings. Their pinned decisions are
  harvested above; those files are removed when this spec is published so
  there is one source of truth. The recommendations document that motivated
  the work remains external historical input, superseded where it conflicts
  (notably the nested play-range sketch and any root-required validation
  sketch for masks).
- **Ceiling watch.** Several plumbing files are near the ceiling this spec
  raises to 600 for wave-touched files; the exception is a deliberate
  trade-off to avoid refactor churn inside feature waves. The
  generator-validation extraction is the one structural move, justified by
  two callers sharing the rules, not by line count.
