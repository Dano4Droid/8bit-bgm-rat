Status: ready-for-agent

# Rust API Wave 2: Progression Bulk Create, Song Diagnostics, Batch Ops, CLI 404 Handling

## Problem Statement

An agent driving BGMrat through the localhost operation API (the Chat tab
workflow, via the shipped Python CLI and the `bgmrat-api` skill) still hits four
gaps:

- Building a custom chord progression takes one operation per mask cell —
  dozens of calls, one undo snapshot each, and a partially built progression
  survives if a later call fails. Shipped default progressions include repeat
  entries, so a bulk create that ignored repeats would only solve half the
  format.
- There is no single read that tells an agent whether a song is worth arranging:
  no decoded chord symbol per pattern, no per-pattern melody onset counts,
  pitches, or concentrated-onsets warning, no arrangement view showing where
  drum fills land, and no loop-seam finding. The agent must eyeball pattern
  grids and decode masks by hand, or call several reads and combine them.
- A multi-step edit sequence (create a progression, then generate) is not
  atomic: if a later operation fails, earlier operations stay applied and each
  consumed its own undo snapshot.
- An operation this build does not implement is indistinguishable from an
  unreachable app through the CLI: the app returns a proper 404
  `unknown_operation` envelope, but the CLI's HTTPS transport loses the body
  when the reply resets the connection, reporting `unreachable` (exit 2) instead
  of an API rejection (exit 1).

## Solution

Four additive deliverables, landing as sequential tickets because the three
Rust operations share operation plumbing:

1. **`create_chord_progression`** — a new Fresh-mode library write operation
   that creates a whole chord progression (name, bars, ordered mask and repeat
   entries) atomically with one snapshot and one dirty mark.
2. **`analyze_song`** — a new side-effect-free read operation returning the
   duration read's object (or `null` when unmeasurable), per-pattern decoded
   chord / melody onsets / pitches / warnings, per-slot arrangement details
   including drum-fill provenance, and a loop-seam finding.
3. **`apply_ops`** — a new batch operation that runs a list of allowed
   document-mutation operations sequentially with one snapshot, all-or-nothing
   rollback, and per-op results.
4. **CLI 404 handling** — the Python CLI retries once when a 404's body read
   resets, so the app's `unknown_operation` envelope reaches the caller with
   exit 1.

No file-format change, no GUI change, no new CLI subcommands (new operations
flow through the generic `op` passthrough). Skill guidance in the shipped
`bgmrat-api` skill is patched per ticket.

## User Stories

1. As an API agent, I want `create_chord_progression` to create a whole chord progression in one call, so that building a progression is one operation and one snapshot instead of one per mask cell.
2. As an API agent, I want a created progression to carry an auto-allocated id and appear at the end of the chord library, so that I can use it immediately as a generator's chord without managing ids.
3. As an API agent, I want progression entries to be either mask entries (`loc` + `notes`) or repeat entries (`loc` + `repeat`), so that I can reproduce the repeat-based shape of shipped progressions atomically.
4. As an API agent, I want an entry with both or neither of `notes` and `repeat` rejected at parse, so that malformed entries never reach validation.
5. As an API agent, I want all entry validation (ordered locs, locs in range, mask has a required or tone cell, repeat target is an earlier entry with a matching whole-bar span) to run on the whole progression before anything is written, so that a failure creates nothing.
6. As an API agent, I want a malformed mask refused at parse and a locked pattern pool refused after parse, so that `create_chord_progression` mirrors the refusal order of existing chord-entry edits.
7. As an API agent, I want a successful create to return `{kind, id, name, index, summary}` — `kind: "chords"`, summary `Added chord progression "<name>"` — matching the existing library-item-added result, so that callers use one result shape for library creation.
8. As an API agent, I want `name` accepted as any string with no invented emptiness or uniqueness rule, so that creation does not refuse names the library model itself allows.
9. As an API agent, I want `create_chord_progression` refused while the pattern pool is non-empty, so that all chord progression editing shares the one lock story.
10. As a skill-guided agent, I want the chord-mask cookbook to lead with `create_chord_progression` and keep the per-cell diff only as a fallback, so that progression building is one call, not a recipe of dozens.
11. As an API agent, I want `analyze_song` to return a `duration` object identical to `get_song_duration`, so that one read answers the whole "should I arrange this?" question without a second call.
12. As an API agent, I want `duration` to be `null` when the song cannot be measured (empty arrangement, invalid play range, or uncompilable), so that a mid-work song still gets pattern and arrangement diagnostics instead of a failed read.
13. As an API agent, I want `analyze_song` to be side-effect free (no snapshot, dirty mark, summary, or chat-history entry) and require an open song, so that analysis never changes the song.
14. As an API agent, I want one `patterns` entry per pattern in pool order with `id`, `name`, a decoded `chord` symbol, `melody_onsets`, sorted distinct `melody_pitches`, and `warnings`, so that every pattern is auditable from one read.
15. As an API agent, I want `chord` to decode the pattern's first chord span using a shared Rust decoder that handles explicit base, multi-root masks, and multi-`1` seventh masks, and to be `null` when the pattern has no chord spans, so that I never decode masks by hand.
16. As an API agent, I want chord symbols formatted as `<Note><quality>` (e.g. `C`, `Am`, `Dm7`), so that symbols match how the skill and CLI already speak about chords.
17. As an API agent, I want per-pattern `warnings` to reuse the exact shipped generation warning strings and precedence (empty > single-pitch > sparse), so that generation results and analysis speak one dialect.
18. As an API agent, I want a fourth, lowest-precedence warning `concentrated melody (all onsets in steps 0-4)` for otherwise-healthy melodies whose onsets all fall in steps 0–4, so that clustered melodies are flagged too.
19. As an API agent, I want concentrated-onsets to fire only in `analyze_song`, never changing the already-shipped generation warning contract, so that existing generation consumers see no shape change.
20. As an API agent, I want `melody_onsets` and `melody_pitches` to count only stored pitch notes (holds and rests excluded), matching the shipped warning helper, so that counts and warnings cannot disagree.
21. As an API agent, I want one `arrangement` entry per slot with `slot`, `pattern_id`, `name`, and `drum_fill`, so that I can see where final drum rows land without decoding origins.
22. As an API agent, I want `drum_fill` to be true only when the referenced pattern's stored provenance says the final drum row was used **and** its generation layout activated the drum lane, identical for every slot referencing that pattern, so that the report describes baked drum content rather than row provenance on a drumless pattern.
23. As an API agent, I want a `loop_seam` object with `from_slot`, `to_slot`, and `warning` only when looping is on, the play range is valid, both seam patterns have chord spans, and the seam chords decode equal, and `null` otherwise, so that clean or non-looping songs report no seam finding.
24. As an API agent, I want the seam to follow the play range (`play_end` → `play_start`), require a valid play range (`play_start <= play_end < arrangement len`), and compare the last chord span of the departing pattern with the first chord span of the arriving pattern, so that the warning matches the actual loop point.
25. As a URL-driving API agent, I want `apply_ops` to accept `{"ops": [{"op": "<name>", "payload": {...}}]}` and return `{"applied", "results", "summary"}`, so that a multi-step edit is one request with per-op results preserved.
26. As an API agent, I want every entry of an `apply_ops` batch parsed and class-checked before any operation runs, so that a malformed or disallowed entry rejects the request with nothing executed.
27. As an API agent, I want `apply_ops` to accept only document-mutation operations and refuse reads, playback/app-state operations, file/session operations, `undo`, `redo`, and nested `apply_ops`, so that batch semantics stay simple and side-effect bounded.
28. As an API agent, I want a batch to execute on an isolated transaction copy so that inner view/playback side effects never leak, and on success to commit the resulting song with one snapshot of the pre-batch song only if the document actually changed (clearing redo as normal) and mark dirty once, so that a batch is one undoable unit.
29. As an API agent, I want an all-no-op batch (final song identical to the pre-batch clone) to push no snapshot and leave the dirty flag unchanged, so that retries are harmless.
30. As an API agent, I want a failure at entry `i` (0-based) to leave the live app exactly as before — song byte-identical, view and playback state untouched, undo/redo stacks untouched, dirty flag restored — and report the failing op's code (including `io_error`) with `op <i> (<name>) failed: <original message>`, so that a failed batch leaves no trace and names the culprit.
31. As an API agent, I want inner confirmation flags, chord locks, validation, and per-op result/no-op (`changed: false`) semantics to behave exactly as standalone calls, while snapshot and dirty accounting is owned by the batch (normalized: one snapshot and dirty iff the final song differs from the pre-batch clone — explicitly overriding standalone no-snapshot/dirty-on-noop carve-outs inside a batch), and exactly one outer chat-history summary is recorded for the batch with none per inner operation.
32. As a CLI user, I want a 404 `unknown_operation` response whose first body read resets the connection to be retried once with `Connection: close`, so that the app's real error reaches me with exit 1 instead of a fake `unreachable` exit 2.
33. As a CLI user, I want a genuinely unreachable app (retry also fails or envelope invalid) to still report `unreachable` with exit 2, so that error classification stays truthful.
34. As a skill-guided agent, I want the audit checklist and loop-seam guidance to use `analyze_song`, and a new `apply_ops` section stating allowed ops, atomicity, one snapshot, and index-named failures, so that guidance matches the shipped API.
35. As a maintainer, I want every new operation covered by the generated-reference cross-checks, and `create_chord_progression` to reuse the existing `LibraryItemAdded` output so there is no second library-creation result shape, so that missing parse, dispatch, or reference entries fail tests instead of shipping silently.
36. As a maintainer, I want the chord-symbol decoder fixed and shared (sorted intervals; base, multi-root, multi-`1` seventh support), so that the existing library label defect (non-C roots losing quality) does not propagate.
37. As a maintainer, I want the melody-warning computation shared between generation and analysis, so that the two surfaces cannot drift.

## Implementation Decisions

### Common

- **Additive only; no format change; GUI unchanged.** No song/library file-format
  or schema change. New operations are API-only; no GUI screens, dialogs,
  shortcuts, or behaviour changes. No new Python CLI commands or views — the new
  operations flow through the generic `op` passthrough; the only CLI change is
  the 404 retry fix.
- **Sequenced from shared plumbing.** `create_chord_progression`,
  `analyze_song`, and `apply_ops` all touch shared operation plumbing (request
  variants, classification/name tables, dispatch, outputs, parse dispatch,
  result encoding, operation-reference entries and inventories), so their
  tickets land one at a time in dependency order: progression create →
  analyze_song → apply_ops. The CLI fix is independent and can land anytime.
- **Line-ceiling exception.** Wave-touched operation/API source files may grow
  to 600 lines under this spec (an explicit exception to the usual 400-line
  ceiling), preferring compact plumbing arms. New behaviour belonging to a new
  concern (chord decoder, melody warning, batch executor) goes in a new focused
  module rather than growing an existing one.
- **Empty-object payload convention.** Operations with empty payloads require a
  JSON object and ignore fields (matching `undo`/`redo`).
- **Skill guidance per ticket.** When a Rust ticket lands, its guidance patch in
  the shipped `bgmrat-api` skill lands in the same ticket (cookbook for create,
  audit/seam guidance for analyze, batch section for apply_ops). The generated
  operation reference is hand-authored per operation and cross-checked by
  inventory tests.

### `create_chord_progression`

- Fresh-mode library mutation on the chord library; refused while the pattern
  pool is non-empty via the existing chord lock, with the existing lock message.
- Payload: `{"name": <string>, "bars": <u16>, "entries": [ ... ]}`. No `id`
  field: the id is auto-allocated by the existing next-id rule against the
  current chord ids and built-in chord count. `name` is a required string with
  no emptiness or uniqueness rule (the model enforces none). `bars` is required
  and validated `1..=256`.
- `entries` is a required non-empty array with strictly ascending `loc`s. Each
  entry is `{"loc": <u16>}` plus **exactly one** of `"notes": "<12-digit
  mask>"` or `"repeat": <entry-index>`; both keys present, neither key present,
  or a `null` value for either is rejected at parse. Unknown fields (including
  `base`) are ignored, following existing payload parsing conventions.
- Parse layer rejects: missing or wrong-typed `name`, `bars`, `entries`,
  `loc`, or `repeat` (negative/non-integer too); an entry that is not an
  object; `notes` present but not a valid 12-cell mask (shape is 12 cells with
  digits 0/1/2/3/9), or both/neither of `notes`/`repeat` present — malformed
  masks fail here before the lock check, following the existing whole-mask
  entry edit precedent. An empty `entries` array passes parse (array shape).
- Operation layer refusal order: locked-pool check first, then whole-progression
  validation, then commit; any failure creates nothing. Operation-layer
  validation reuses the existing chord-progression rules: `bars` in `1..=256`;
  `entries` non-empty with strictly ascending locs all `< bars * 16`; each mask
  has at least one `1` or `3` cell (no root-required rule; multi-root masks
  legal); each repeat target is an earlier entry index with whole-bar source
  and target locs, equal spans, and spans a multiple of 16 steps. Entry-specific
  failures name the offending 0-based entry index and reason; a `bars` range
  failure names `bars`.
- Success: one snapshot, one dirty mark, progression appended to the chord
  library, reusing the existing `LibraryItemAdded` output variant so result
  encoding stays one shape. Result exactly `{"kind": "chords", "id": <new-id>,
  "name": <name>, "index": <index in the chord library list>, "summary": "Added
  chord progression \"<name>\""}`.
- Fresh-mode only; no GUI variant.

### `analyze_song`

- New read operation; payload is the empty-object contract; requires an open
  song (`not_found` otherwise). Side-effect free: no snapshot, dirty mark,
  summary, or chat-history entry. Works on an empty pattern pool / empty
  arrangement, returning empty arrays and `loop_seam: null` (with `duration:
  null`).
- Result top-level shape: `{duration, patterns, arrangement, loop_seam}`.
- **Play-range validity** (shared by `duration` and `loop_seam`): arrangement
  is non-empty and `play_start <= play_end < arrangement.len()` — exactly the
  predicate `get_song_duration` checks. An invalid range is never an error in
  `analyze_song`; it makes `duration` and `loop_seam` `null`.
- **`duration`**: the exact flat object `get_song_duration` returns (`bpm`,
  `speed`, `play_start`, `play_end`, `play_range_bars`, `meter {num, den}`,
  `step`, `seconds_per_bar`, `estimated_seconds`, `looping`,
  `has_timing_overrides`) produced by the same shared duration code — no
  second formula. **`null`** when duration cannot be measured (empty
  arrangement, invalid play range, or uncompilable song — every case where
  `get_song_duration` refuses); the other sections are still computed.
- **`patterns`**: one entry per pattern in the song pool, always in pool
  order — including when the arrangement is empty (a non-empty pool with an
  empty arrangement still lists its patterns; only `duration` and `loop_seam`
  become `null`):
  `{"id", "name", "chord", "melody_onsets", "melody_pitches", "warnings"}`.
  - `chord`: decoded symbol of the pattern's first chord span (lowest stored
    span), or `null` when the pattern has no chord spans. Raw `chord_spans`
    remain available via `get_song`.
  - `melody_onsets`: count of stored melody-lane pitch notes (holds and rests
    are not onsets) — same rule as the shipped generation warning helper.
  - `melody_pitches`: sorted ascending distinct MIDI pitches of those onsets
    (`[]` when none).
  - `warnings`: array (possibly empty), at most one warning per pattern, reusing
    the shared melody-warning function and the exact shipped strings/precedence:
    zero onsets → `pattern <id> (<name>): melody lane empty`; all onsets at one
    pitch → `pattern <id> (<name>): single-pitch melody`; 2–3 onsets over at
    least two pitches → `pattern <id> (<name>): sparse melody (<n> onsets)`;
    otherwise healthy (≥4 onsets, ≥2 pitches) with every onset in steps 0–4 →
    new fourth, lowest-precedence category `pattern <id> (<name>): concentrated
    melody (all onsets in steps 0-4)`.
  - Concentrated-onsets fires only in `analyze_song`; `generate_song` and
    `regenerate_pattern` keep their shipped three-rule warning contract
    unchanged.
- **Chord decoder (new shared Rust function):** root = explicit entry `base`
  when present, else the derived root (last `2` cell, else `0`); chord tones
  are roles `1`, `2`, and `3` (so multi-`1` seventh masks work); interval per
  tone = `(cell index + 12 − root) % 12`, **sorted ascending**; quality from the
  existing table (empty, `m`, `dim`, `aug`, `7`, `maj7`, `m7`, `m7b5`, `dim7`,
  `sus2`, `sus4`; unmatched interval set → empty quality). Symbol is
  `<Note><quality>` with uppercase sharp-spelled note names reusing the
  existing table (`C, C#, D, D#, E, F, F#, G, G#, A, A#, B`), e.g. `C`, `Am`,
  `Dm7`, no roman numeral. The existing library label's `VI Am` form may
  compose roman + this symbol later; its current implementation computes
  root-relative intervals in cell-index order **without sorting**, so
  non-C-root masks whose chord tones wrap past the root (e.g. the Am worked
  mask, root at cell 9) produce unsorted interval lists and lose quality — the
  shared decoder sorts and is the only decoder new code calls.
- **`arrangement`**: one entry per arrangement slot in slot order:
  `{"slot", "pattern_id", "name", "drum_fill"}`. `slot` is 0-based; `name` is
  the referenced pattern's name (`""` if the id is dangling — never fail the
  read); `drum_fill` is `true` iff the referenced pattern's stored
  origin records the final drum row **and** that origin's generation layout
  activated the drum lane. `false` when origin is absent or its generation
  layout had drums disabled (drumless generation never bakes drum content even
  when the provenance row says final; later layout edits do not change baked
  steps — the generation layout is the one that decided what was baked). Same
  value for every slot referencing the same pattern (playback plays baked
  steps, not a re-render).
- **`loop_seam`**: `{"from_slot": play_end, "to_slot": play_start, "warning":
  "same chord (<symbol>) across loop seam"}` only when looping is on, the
  play-range validity predicate holds, both seam-side patterns have chord
  spans, and their chords decode to the same symbol. Seam sides follow the
  play range: last chord span (greatest `loc`) of the `from_slot` pattern vs
  first chord span (least `loc`) of the `to_slot` pattern. Otherwise `null`.

### `apply_ops`

- New batch operation classified as a document mutation. Payload
  `{"ops": [{"op": "<operation-name>", "payload": <object>}, ...]}`; `ops` is a
  required non-empty array; each entry's `payload` is optional and defaults to
  `{}`. Inner payloads are parsed with the existing per-operation parse
  dispatch. All entry indices in parse and failure messages are 0-based.
- Allowed inner operations: document-mutation class only, **excluding** `undo`,
  `redo`, and `apply_ops` itself (no nesting). Reads, playback/app-state,
  file/session operations are refused. An unknown or disallowed op name rejects
  the whole request before anything executes.
- Up-front parse: every entry is validated (object with string `op`; allowed
  class; inner payload parses) before the first operation runs. Any failure
  rejects with `validation_failed` whose message is `op <i> (<name>): <reason>`
  when the name parsed, else `op <i>: <reason>`; nothing executes.
- Open-song guard: after request parse and before any execution, `apply_ops`
  requires an open song; otherwise it refuses `not_found` (no pre-batch clone
  exists to run against).
- **Transaction boundary.** Inner operations run sequentially in order through
  the shared operation dispatch on the UI thread against an isolated transaction
  copy of the app. The transaction copy retains: a clone of the live song, the
  same built-in library, the live workspace directory (so template/library file
  reads such as `apply_template` resolve), the live `input_octave`, the live
  `filename`, empty undo/redo stacks, and `dirty: false`. It also retains
  **read-only snapshots of the two pieces of live state that allowed operations
  read during validation**: (a) whether the live transport is playing, mirrored
  on the stub audio's position so `transpose_step_range`'s while-playing
  `forbidden` guard matches a standalone call; (b) the live open generator form
  when the generator overlay is open, used by preset creation so a batch creates
  the same preset a standalone call would. Writes to either snapshot stay
  confined to the transaction. The audio handle is a no-op stub that mirrors
  only the live playing/position state for guards and swallows set-library,
  set-looped, and stop calls. All other view/playback state is inert (no
  tracker or library preview, no markers, zero selections and scrolls, empty
  status and export summary, inert API/chat/settings subsystems). Document-
  mutation operations that synchronize view or playback state
  (`generate_song`, `apply_template`, `set_song_looping`, play-range edits,
  transpose, regeneration, …) therefore cannot leak those side effects into
  the live app; inner snapshot pushes and chat-history recording are suppressed
  and are reconciled by the consolidated commit sync below. Inner operations
  keep their own validation, chord locks, confirmation flags (payload fields
  where the op has them), and `changed: false` no-op semantics. An inner
  `confirmation_needed`, `not_found`, `forbidden`, `validation_failed`, or
  `io_error` (e.g. from `apply_template`) fails the batch.
- Success: compare the transaction's final song with the pre-batch clone. If
  they differ:
  1. Push **one** snapshot of the pre-batch song (clearing redo per the normal
     snapshot-push rule).
  2. Install the transaction song as the live song, mark dirty once, and
     invalidate the export summary.
  3. Synchronize live audio from the committed song once: refresh the live
     audio library from the song's libraries and the looped flag from the
     song's looping setting.
  4. Run the consolidated live commit sync once (the batch-level replacement
     for all per-op view/playback side effects the transaction copy suppressed):
     - Replay for each inner result, in entry order, every per-output view
       follow-up the API drain applies to a standalone call: pattern deletion →
       pool selection fallback to the first pattern and arrangement-selection
       clamp; arrangement slot removal → arrangement-selection clamp;
       step/timing/lane edits while the tracker is open → refresh
       `tracker_lane_tone`; layout update or changed transpose commit for the
       tracker's displayed pattern → refresh tracker lanes; template apply →
       stop library preview; library item deletion on the current library page
       → clamp the library cursor.
     - Then normalize the batch-wide effects assumed from operation-internal
       side effects: any changed batch stops Song/Tracker playback if running
       and clears markers once (a changed batch never leaves a transport playing
       over rewritten song data); refresh tracker lanes when the tracker is
       open; repair stale selections (a dangling pool selection falls back to
       the first pattern, arrangement selection clamps to the arrangement
       length); and when an inner `generate_song` result replaced the pool and
       arrangement, reset pool selection to the first pattern (or none),
       arrangement selection to 0, and both Song-page scrolls to 0, matching
       standalone generation.
  If the final song is byte-identical to the pre-batch clone, push no snapshot,
  do not mark dirty (explicitly normalizing standalone
  no-snapshot/dirty-on-noop carve-outs inside a batch), run no follow-ups, and
  leave the live app entirely untouched. Result exactly `{"applied": <n>,
  "results": [<each entry's normal result JSON object, in order>], "summary":
  "Applied <n> operation"}` where `n` is the number of entries in `ops` (all
  executed on success, whether or not each entry changed anything), with
  singular `operation` for `n = 1` and plural `operations` otherwise. The outer
  `apply_ops` output carries this summary as its operation summary, so exactly
  one chat-history entry is recorded for the batch (per the normal
  API-origin document-mutation rule) and none for inner operations.
- Failure at entry `i`: the transaction is discarded — the live app is
  untouched (song byte-identical, view/playback state, undo and redo stacks,
  dirty flag, export summary all as before). Return the failing operation's
  error code with message `op <i> (<name>) failed: <original message>`. A
  single-entry batch is legal; an empty `ops` array is `validation_failed`.

### CLI unknown-op handling

- Fix lives in the Python CLI's HTTPS transport only; the app's 404 envelope is
  already correct and no Rust change is made.
- Inside the transport's `HTTPError` branch, if reading the error body raises
  `OSError`/`http.client.HTTPException`, retry the same request once with an
  explicit `Connection: close` header on a fresh connection, then parse the
  retry's body. If the retry also fails, or the body is not a valid envelope,
  the existing `unreachable` verdict (exit 2) stands. A recovered 404 envelope
  surfaces as the API failure `unknown_operation` (exit 1).
- Tests stub both seams the transport touches before opening a URL — the SSL
  context factory (a fake context) and the URL opener — and invoke through the
  CLI entry point so exit codes and output are asserted. First attempt returns
  an error whose body read raises `ConnectionResetError` (WinError 10054), the
  retry's request carries `Connection: close` and returns the `unknown_operation`
  404 envelope → API failure with that code and CLI exit 1; second test where
  the retry also resets → `unreachable` and exit 2. No live server, no fixed
  ports, no socket flakes.

### Consequent skill patches

- R4 ticket: chord-mask cookbook leads with `create_chord_progression` (mask
  and repeat entries in one atomic call); per-cell diff demoted to fallback;
  state the lock and validation refusals.
- `analyze_song` ticket: post-generation audit checklist teaches `analyze_song`
  (decoded chords, onset counts/pitches, warnings incl. concentrated-onsets,
  arrangement fills, loop seam); loop-seam paragraph points at `loop_seam`; the
  checklist's `>= 3` threshold conflict is resolved in favor of the shipped
  `2–3 onsets = sparse` rule.
- `apply_ops` ticket: skill section states allowed operations, up-front parse,
  isolated transaction with one snapshot only when changed, failure leaves the
  live app untouched and names the failing 0-based index, and the result shape
  (including that `applied` counts executed entries).
- CLI ticket: no skill text change.

## Testing Decisions

- A good test asserts observable behaviour through public seams only: operation
  execution results and resulting app state (document equality, undo/redo stack
  contents, dirty flag, snapshot counts, chat-history recording) at the
  existing operation-execute seam; encoded JSON results and
  operation-reference/inventory cross-checks at the existing API seam; CLI
  stdout/stderr and exit codes through the existing Python harness plus stubbed
  SSL-context and URL-opener seams for the transport retry. No new test
  architecture, no live network, no fixed ports, no source-text assertions.
- Contracts are asserted verbatim: warning strings, result shapes, summary
  strings, chord symbols on hand-specified masks (including base override,
  multi-root derived root, multi-`1` seventh, non-C roots), and duration
  `null` cases. Decoded symbols and durations in tests are hand-computed
  expectations, never recomputed by calling the decoder under test.
- `create_chord_progression`: tests cover mask-only and repeat-entry creates,
  auto id allocation, result shape with `kind: "chords"`, refusal order (parse
  malformed mask / both-or-neither / null field before lock, locked pool before
  operation validation, empty entries, `bars` range, unsorted locs, out-of-range
  loc, mask without required/tone, repeat target not earlier / mismatched
  span), ignored unknown fields including `base`, nothing created on failure,
  one snapshot + dirty on success, and reference entry presence.
- `analyze_song`: tests cover empty pool with `duration: null`, non-empty pool
  with empty arrangement listing patterns while `duration`/`loop_seam` stay
  `null`, healthy song with duration object equal to `get_song_duration`,
  invalid play range yielding `duration: null` and `loop_seam: null` while the
  read succeeds, each warning category and precedence including
  concentrated-onsets (and that generation warnings do not gain it), chord
  decoding edge cases (including sharp spelling of accidental roots), arrangement
  `drum_fill` for duplicated slots, missing origins, drumless generation
  layouts, and a song whose generator layout enables drums after a drumless
  generation (still false — baked steps decide), `loop_seam` present/absent
  cases (looping off, invalid range, clean seam, same chord via play range),
  and side-effect freedom (no snapshot/dirty/summary).
- `apply_ops`: tests cover batch success with one snapshot and per-op results
  (`applied` = number of entries, singular/plural summary, one chat-history
  entry for the outer batch), all-no-op batch leaving no snapshot and unchanged
  dirty flag, normalized snapshot/dirty for a single-entry batch of a
  standalone carve-out op (e.g. `set_play_range`), no-open-song `not_found`,
  each failure phase (parse-time non-object entry / missing or non-string `op`
  / disallowed or nested op / malformed inner payload, execution-time
  validation/confirm/`io_error`) leaving the live app untouched —
  byte-identical song, view/playback state and markers unchanged, untouched
  undo/redo stacks, unchanged dirty flag and export summary — and 0-based
  index-named error messages; standalone-equivalent validation inside a batch
  (`transpose_step_range` refused while the live transport is playing; preset
  creation reads the live open generator form); and success-commit sync tests
  (live audio library/looped refresh; changed batch stopping a playing
  Song/Tracker transport and clearing markers — including play-range and
  regeneration cases; regeneration/rebuild refreshing tracker lanes when the
  tracker displays the pattern; `generate_song` result resetting pool and
  arrangement selection and scrolls; template apply stopping preview; pattern
  deletion repairing selection; layout/transpose refreshing tracker lanes when
  open; unchanged batch running none).
- CLI transport: the two stub-opener/context tests described above, asserting
  the retry request carries `Connection: close` and that exit codes and output
  are right.

## Out of Scope

- Full CLI chord-symbol decode in `library chords` (C2-full) and pattern header
  chord name + controls listing (C3); these become unblocked once the shared
  decoder exists and are separate work.
- `regenerate_pattern` explicit seed and dry-run preview (R7).
- Slot-level variation / arrangement overrides (R9) — needs a file-format
  decision first.
- GUI transport duration display, GUI library label restyling, and any GUI
  surface for the new operations.
- Undo label stack; auditing or changing pre-existing no-snapshot carve-outs
  (standalone carve-outs stay as they are; batches normalize snapshot/dirty
  accounting).
- Ticket breakdown and blocking edges — produced afterward by `to-tickets`.

## Further Notes

- The recommendations document sketched per-pattern warnings as short strings
  (`"single-pitch melody"`); this spec supersedes that with the full shipped
  strings (`"pattern 5 (G): single-pitch melody"`) so generation and analysis
  share one warning vocabulary.
- The recommendations document's `create_chord_progression` sketch drew only
  mask entries; 12 of 24 shipped default progressions use repeat entries, so
  this spec includes repeat entries in the create payload.
- The recommendations document asked the spec to reconcile the S3 checklist's
  `melody onsets >= 3` with the shipped `2–3 onsets = sparse` rule; resolved in
  favor of the shipped rule, with concentrated-onsets added as a separate
  fourth category.
- Existing library/codebase observations: the library chord label computes
  root-relative intervals in cell-index order without sorting, so non-C-root
  masks whose chord tones wrap past the root (e.g. the Am worked mask, root at
  cell 9) lose their quality; the shared decoder introduced here sorts
  intervals and fixes that defect wherever it is reused.
- Grilling covered only the spec; ticket granularity and blocking edges are
  deliberately left to the subsequent `to-tickets` step.
