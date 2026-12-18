Status: ready-for-agent

# Post-Replay Friction: One-Op Generation, Whole-Candidate Stats, No-Op Cleanliness

## Problem Statement

The strict 10-step acceptance replay ran green against release `1309dec`, but
three frictions remained that a passing replay still exposed:

- **Generation demands a ceremonial round trip.** The app stores the song's
  generator block and generates from exactly that block, yet the operation API
  requires the caller to echo the whole block back: `generate_song` without a
  `generator` field is rejected `validation_failed: generator is required`,
  even after an `update_generator` call just stored the intended block. The
  only path is read → strip → heredoc resend — three calls plus shell plumbing
  (temp file, heredoc) that the `--file` feature and Windows payload guidance
  exist to avoid. The GUI generates from the displayed block with one action;
  the API demands a mirror.
- **Seed audition is melody-blind for the accompaniment, and commits are
  unverified.** A dry-run candidate reports melody onset count, pitches and
  warnings only. The bass, sub and drum shapes of the candidate are invisible
  until commit, so an agent auditioning seeds cannot judge the rhythm or the
  accompaniment numerically — the same grid-eyeballing problem the analysis
  read solved for melody. And after committing, the result carries only
  `warnings`: the stats just previewed are not echoed, forcing a
  post-commit re-read to confirm what changed.
- **A no-op play-range write dirties the song.** `set_play_range` and
  `reset_play_range` mark the song dirty even when they changed nothing (they
  answer `changed: false`), the only document mutations with that carve-out.
  Every other operation in the API answers `changed: false` with no snapshot
  *and* no dirty mark. An agent that replays a configuration step as a no-op
  ends up with a dirty file it did not intend to modify.

## Solution

Three additive deliverables in the operation API, each removing one friction:

1. **`generate_song` works from the stored generator block.** The
   `generator` payload field becomes optional: absent or `null` means
   "use the song's current generator block verbatim" — the block the caller
   can read with `get_song_generator` and the same block the GUI overlay
   generates from. A full explicit block is still accepted and behaves exactly
   as today (validated, generated from, and committed as the song's
   generator block). `update_generator {chord: 24, speed: 240}` followed by
   `generate_song {"confirm": true}` becomes the one-call-per-step sequence
   the GUI already enjoys.
2. **Whole-candidate stats on regeneration previews, echoed on commit.**
   The dry-run `candidate` object of `regenerate_pattern` and
   `regenerate_arrangement_slot` gains `bass_onsets`, `sub_onsets` and
   `drum_onsets` alongside the existing melody fields. Commit results echo
   the identical candidate block beside `warnings`, so the caller sees the
   same numbers the preview promised.
3. **No-op play-range writes leave the song clean.** `set_play_range` and
   `reset_play_range` mark the song dirty and clear the export summary only
   when the range actually changed; a `changed: false` response no longer
   dirties the document. This aligns them with every other document
   mutation's no-op semantics.

Plus one docs change: a paragraph in the skill teaching that a run of
pattern renames (or any small set of independent mutations) is best sent as
one `apply_ops` batch — one snapshot, one history summary — with the
eight-rename ending of the acceptance replay as the example.

No file-format change, no GUI change, no new operations, no new CLI
subcommands. Skill and operation-reference updates land with the code they
document.

## User Stories

1. As an API agent, I want `generate_song` to accept an absent or `null`
   `generator` and generate from the song's current stored generator block,
   so that after `update_generator` I need no read-and-resend round trip.
2. As an API agent, I want the stored-block path to validate the block
   exactly as an explicit block today, so that a stale or invalid stored
   block fails with the same message before anything changes.
3. As an API agent, I want a full explicit `generator` block to keep working
   verbatim, so that existing callers and recorded payloads are unaffected.
4. As an API agent, I want the `generate_song` result shape to stay
   `{patterns, bars, warnings, summary}` in both modes, so that no consumer
   has to distinguish which path ran.
5. As an API agent, I want the confirm and locked-pool rules to apply
   identically in both modes, so that replacing a non-empty pool always
   requires `confirm: true` regardless of where the block came from.
6. As an API agent, I want `generate_song` inside an `apply_ops` batch after
   an `update_generator` entry to use the block that entry stored, so that
   "configure then generate" is one atomic, one-snapshot batch.
7. As an API agent, I want a failed generation (stored or explicit) to
   change nothing — no commit of the block, no pool replacement — so that a
   validation failure cannot half-apply.
8. As an API agent, I want `generate_song` without `generator` to succeed
   even on a fresh song whose stored block is the untouched default, so that
   "generate with what's there" is always expressible.
9. As an API agent, I want the operation reference's `generate_song` entry
   to document the optional field and the absent-means-stored rule, so that
   the next agent does not rediscover the ceremony.
10. As a skill-guided agent, I want the skill's generation guidance to lead
    with the stored-block path (`update_generator` → `generate_song` with no
    `generator` field), so that my default workflow is the short one.
11. As an API agent, I want a dry-run `regenerate_pattern` candidate to
    report `bass_onsets`, `sub_onsets` and `drum_onsets` beside the melody
    stats, so that I can judge a candidate's accompaniment numerically
    before committing.
12. As an API agent, I want `regenerate_arrangement_slot` dry-runs to carry
    the same candidate fields, so that auditioning a slot variant speaks the
    same dialect as auditioning a pattern.
13. As an API agent, I want candidate onset counts to describe exactly the
    post-freeze, post-override candidate that commit will write — frozen
    lanes counted as stored, overridden rows counted as overridden — so that
    preview numbers can never disagree with committed reality.
14. As an API agent, I want the candidate keys present for every lane with
    `0` for lanes the layout lacks, so that the result shape is stable and I
    never special-case a layout.
15. As an API agent, I want a commit result to echo the identical candidate
    block beside `warnings`, so that confirming "the commit did what the
    preview said" needs no post-commit re-read.
16. As an API agent, I want melody counting to keep its exact existing
    semantics (stored pitch notes only; holds and rests excluded) and the
    other lanes to count their stored notes the same way (a lane cell is an
    onset when its note is a pitch or a drum key; holds and rests are not),
    so that all four counts share one honest definition.
17. As an API agent, I want the operation reference and skill audition
    guidance updated to the new candidate fields, so that documentation
    cannot regress to the melody-only shape.
18. As an API agent, I want `set_play_range` that does not change the range
    to answer `changed: false` and leave the song clean, so that replaying a
    configuration step does not dirty my file.
19. As an API agent, I want `reset_play_range` on an already-full range to
    also leave the song clean, so that both play-range operations behave
    alike.
20. As an API agent, I want a changed play range to keep its current
    behavior — one `Set play range a-b` summary, dirty mark, playback stop —
    so that real changes are unaffected.
21. As an API agent, I want no undo snapshot consumed by a play-range write
    in either case, so that the existing no-snapshot carve-out for these
    operations is preserved exactly.
22. As a skill-guided agent, I want a skill paragraph teaching `apply_ops`
    for multi-rename sequences with the eight-rename example, so that my
    naming passes consume one snapshot and one history entry instead of
    eight each.
23. As an API agent, I want the standalone no-op alignment to hold inside
    `apply_ops` batches too, so that batch results and dirty accounting stay
    consistent with standalone semantics.
24. As a maintainer, I want the play-range dirty decision stated in the
    operation-reference entries, so that the carve-out's removal is
    documented, not silent.
25. As a maintainer, I want the generate-song stored-block path and the
    candidate stats to reuse the existing validation and counting helpers,
    so that no second formula can drift.

## Implementation Decisions

### Common

- **Additive only; no format change; GUI unchanged.** No song or library
  file-format change; no GUI screen, dialog, shortcut, or behavior change;
  no new operation names and no new CLI subcommands — everything flows
  through the existing `op` passthrough and existing views.
- **Docs sync per ticket.** Each code ticket lands its operation-reference
  entry update and its `bgmrat-api` skill patch in the same ticket. The
  generated operation reference is hand-authored per operation and
  cross-checked by inventory tests, so reference edits are test-covered.
- **Reuse shared helpers; no second formula.** The stored-block path
  validates through the same generator-validation path an explicit block
  takes today. Candidate lane counts extend the same post-freeze candidate
  object the melody stats already read. Play-range no-op cleanliness is a
  condition on the existing `mark_edited` call, not a new accounting scheme.

### `generate_song` stored-block path

- Payload field `generator` becomes optional: `{"confirm": true}` (or with
  `generator: null`) resolves to the open song's current generator block.
  Resolution happens at execution, not parse — the block is whatever the
  song holds when the operation runs, which makes the `apply_ops`
  "configure then generate" sequence work.
- Validation order is unchanged: absent/explicit resolution first (absent can
  never fail — every song has a generator block), then generator validation,
  then the confirm-over-non-empty-pool rule, then generation — exactly the
  shipped order. A stored block that fails validation is rejected with the
  same `validation_failed` message an explicit block would give, and changes
  nothing (no block commit, no pool replacement).
- Explicit blocks behave verbatim as today, including being committed as the
  song's generator block on success. The stored-block path commits nothing
  new — the block it generates from is already stored; the pool and
  arrangement replacement is the same single-snapshot edit as today.
- Result shape unchanged in both modes:
  `{patterns, bars, warnings, summary}`; `warnings` semantics unchanged.
- Parse layer: `generator` present must be a valid generator object
  (existing message); `generator` absent or JSON `null` passes parse and
  resolves at execution. Unknown top-level fields are ignored per existing
  payload conventions.

### Candidate stats on regeneration previews and commits

- The dry-run `candidate` object of `regenerate_pattern` and
  `regenerate_arrangement_slot` becomes
  `{melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets,
  warnings}` — three additive keys, existing keys unchanged, `warnings`
  unchanged (same shipped three rules, melody-only).
- Key stability: the three new keys are always present, never omitted. A
  lane with no stored cells counts `0`; a layout without the lane generates
  no cells for it, except lanes kept verbatim by freeze, which count their
  stored cells even when the candidate's layout disables that lane
  (ADR 0001).
- Onset definition, one rule for all four lanes: a stored cell counts when
  its note is a pitch or a drum key; holds and rests are not onsets. This is
  the melody rule (stored pitch notes only) extended to pitched and
  percussion lanes; it matches how the pattern stats view counts lanes.
- Counts come from the same post-freeze candidate the melody stats already
  use: frozen lanes count as stored; overridden rows and parameters count as
  overridden — preview numbers describe exactly what commit will write.
- Commit results of both operations echo the identical candidate object
  beside `warnings` (a new `candidate` key on the commit result). The
  dry-run marker fields (`dry_run: true, changed: false`) and all other
  commit fields are unchanged.
- No `reverb` key: the layout's reverb lane is intentionally excluded from
  candidate stats (melody/bass/sub/drums only), matching the melody-warnings
  scope; analysis-style reverb emptiness stays the analysis read's job.

### Play-range no-op cleanliness

- `set_play_range` and `reset_play_range` call `mark_edited` (dirty flag,
  status clear, export-summary clear) only when the resulting range differs
  from the current one. A no-op call answers the same `changed: false`
  result JSON as today (with summary suppressed as today) but leaves the
  dirty flag, status line and export summary untouched.
- The existing carve-outs that remain: no undo snapshot for these
  operations in either case, and a changed range still stops playback.
- The manual GUI reset path keeps its own behavior; only the operation API's
  two play-range operations align with the rest of the API surface.

### Skill tip: batch renames

- One paragraph in the skill's batched-edits section (or its arrangement
  recipes, whichever fits the flow better): renaming several patterns is a
  textbook `apply_ops` use — one batch of `rename_pattern` entries = one
  snapshot, one dirty mark, one history summary, versus one each standalone.
  Example: the eight renames that end the acceptance replay.

## Testing Decisions

- A good test asserts observable behavior through the existing seams only:
  operation execution results and app state (document equality, dirty flag,
  undo/redo stack contents, playback state, chat-history recording) at the
  operation-execute seam; encoded JSON result shapes and
  operation-reference/inventory cross-checks at the API seam. No new test
  architecture, no new seams, no Python CLI changes (the CLI forwards op
  JSON verbatim; no new Python tests), no live network, no fixed ports, no
  source-text assertions.
- Contracts asserted verbatim: the exact candidate key set on dry-run and
  commit results (hand-computed onset expectations, never recomputed by the
  code under test), the stored-block and explicit-block results being
  identical shapes, the no-op play-range result JSON, and reference entry
  text.
- `generate_song`: tests cover the absent/null `generator` path generating
  from the stored block with a result identical to sending that block
  explicitly; the stored-block path validating and failing before anything
  changes when the stored block is invalid; explicit full block unchanged;
  confirm rule enforced in both modes; fresh song (default stored block)
  generating without `generator`; the `apply_ops` sequence
  `update_generator` → `generate_song` (no `generator` field) generating
  from the entry-stored block, and the same sequence rolling back cleanly
  when a later entry fails; no block commit on a failed generation.
- Candidate stats: tests cover the exact new key set on both dry-run shapes
  (wire tests already pin the exact key list — they move with the change);
  commit results carrying the identical candidate object; counts matching
  `analyze_song`-style hand-computed expectations for the same pattern;
  melody counting unchanged (holds/rests excluded); a layout without sub
  reporting `sub_onsets: 0`; freeze preserving stored cells in the counts;
  an overridden row counted as overridden; dry-run side-effect freedom
  unchanged (no snapshot/dirty/tracker refresh).
- Play range: tests cover a no-op `set_play_range` answering `changed:
  false` with the song not dirty, export summary intact, no snapshot and
  playback untouched; a no-op `reset_play_range` likewise; a changed range
  keeping today's behavior (dirty, summary, playback stop, still no
  snapshot); the existing carve-out test updated to the new contract rather
  than re-pinned to the old behavior; a batch containing a no-op play-range
  entry keeping the all-no-op-batch no-snapshot guarantee.
- Skill/reference: the reference cross-check tests keep parse, dispatch and
  reference tables in lockstep; the skill patch is verified by the same
  cross-surface review pass prior waves used (tracker/README/skill sync).

## Out of Scope

- The F3 replay extension — exercising R9 slot regeneration + freeze, the
  loop-seam warning and the estimator override path live against the
  shipped release. It is a no-code live run, deliberately left out of this
  spec; it happens after this spec's items are implemented, recorded in the
  external findings/recommendations docs plus a short summary here in the
  tracker.
- Partial generator merge (the findings' option B): accepting a partial
  `generator` object merged over the stored block. Option A (absent = use
  stored) removes the ceremony; option B would redefine what gets committed
  and can be added later without breaking option A.
- Whole-view golden fixtures for shaped CLI output (C6 optional cleanup).
- GUI transport duration display, GUI library chord-label decode quality,
  and any GUI surface for these operations.
- The `cycle_song_bpm` carve-out and any other pre-existing no-op dirty
  semantics outside the two play-range operations.
- Ticket breakdown and blocking edges — produced afterward by `to-tickets`.

## Further Notes

- The findings file proposing these items
  (`C:\development\github\games\8bit-bgm-rat-exe\latest_findings.md`) lives
  outside the repo and is unversioned; this spec is the versioned decision
  trail for F1, F2, and the F4 play-range alignment. The F4 skill tip and
  the F3 recording plan are pinned here too so nothing depends on the
  external file.
- Verified against the shipped code: `generate_song`'s parser requires the
  field; `generate_song_op` commits whatever block it receives; the dry-run
  candidate serialization pins the exact key list in wire tests; the
  play-range operations call `mark_edited` outside any changed gate (on the
  non-early-return path) with doc comments stating the carve-out. Two tests
  pin the removed behavior and get updated rather than re-pinned: the API
  test asserting the carve-out, and the operation-level no-op test
  asserting a same-handle set marks the song dirty.
- The findings file also claimed the caller must "strip the additive `bpm`
  field" before resending the generator block; `bpm` is a top-level sibling
  of `generator` in the response, not a block field, so no stripping is
  needed and none is assumed here.
- The grilling round settled: scope F1 + F2 + F4 (F3 live run after
  implementation, outside the spec; C6 out; GUI out); F1 option A only;
  F2 always-present keys with commit echo; F4 aligned ops + skill tip;
  Rust operation-level seams only; docs sync per repo convention.
