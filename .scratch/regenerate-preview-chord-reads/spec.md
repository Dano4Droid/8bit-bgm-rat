Status: ready-for-agent

# Regeneration Preview (Explicit Seed / Dry-Run) and Decoded Chord Reads

## Problem Statement

An agent driving BGMrat through the localhost operation API (the Chat-tab
workflow via the shipped Python CLI and `bgmrat-api` skill) is still blocked
from a strict, numerical arrangement workflow:

- `regenerate_pattern` can only re-roll the seed (`keep_seed: false` →
  origin seed + 1) or reuse it (`keep_seed: true`). There is no way to ask for
  a specific candidate seed, and no way to preview a candidate before
  committing it. A bad roll costs a snapshot/dirty cycle (now undoable, but
  still blind), and the agent cannot audition several seeds and keep the best.
- The mid-arrangement CLI reads still lose chord detail that the app already
  knows how to decode:
  - `library chords <id>` decodes only the root pitch class in Python, never
    chord quality, so `Am` displays as `A`, non-C-root qualities are lost, and
    repeat entries show no symbol at all beyond a one-level target root.
  - `pattern <id>` shows chord-span locations but not the decoded chord symbol
    in its header, and lane-cell control overrides (`tone`, `volume`, `gate`)
    are invisible without `--json` or raw document inspection.

The Rust side already owns a correct sorted-interval chord decoder and shared
melody statistics, but the CLI cannot call them without a second round trip or
duplicating the algorithms in Python — both undesirable.

## Solution

One combined, additive delivery:

1. **`regenerate_pattern` explicit seed and dry-run preview.**
   - Optional `seed` (u64) requests an explicit candidate seed instead of the
     derived one; supplying `seed` together with a non-null `keep_seed` is
     rejected as a conflict.
   - Optional `dry_run: true` runs the same preparation and generation as a
     commit and returns the candidate's shared melody statistics and shipped
     three-rule warnings, while changing nothing: no snapshot, dirty mark,
     playback stop, marker/tracker side effect, summary, or chat-history
     entry.
   - The effective seed is reported on both committed and dry-run results; the
     commit still stores it in the pattern's origin so later derived
     regenerations continue from it.

2. **Rust-decoded chord symbols in API reads.**
   - `get_library` chord entries gain an additive API-only `symbol` field
     (`C`, `Am`, `Dm7`, …) decoded from the shared Rust decoder; repeat entries
     resolve their repeat chain to the target mask and report its symbol.
   - `get_song` `document.patterns[]` gains an additive API-only `chord` field
     decoded from the pattern's lowest-loc chord span, using the same rule and
     field name as `analyze_song`.
   - No file-format/schema change; derived fields exist only in wire results.

3. **CLI remaining chord views.**
   - `library chords <id>` replaces its Python root-only decoder with the
     Rust-provided `symbol` for entries and repeat lines.
   - `pattern <id>` appends `chord: <symbol>` to the header when present and
     adds a `controls:` line listing explicit non-null lane-cell control
     overrides, full-pattern scope.
   - Python contains no chord decoder; missing/null symbols render `-` with no
     fallback derivation.

No GUI change. The strict 10-step acceptance replay becomes possible once these
land but is follow-up verification, not part of this spec.

## User Stories

1. As an API agent, I want to call `regenerate_pattern` with an explicit `seed`, so that I can reproduce a chosen generation candidate instead of gambling on seed+1.
2. As an API agent, I want an explicit `seed` used verbatim and stored as the pattern's origin seed on commit, so that later `keep_seed: true` reuses it and `keep_seed: false` re-rolls `seed + 1`.
3. As an API agent, I want `seed` absent or null to keep today's derived seed behavior (origin seed or song generator seed; `keep_seed` false = +1, true = reuse), so that existing callers see no change.
4. As an API agent, I want a payload supplying both a non-null `seed` and a non-null `keep_seed` rejected with `validation_failed` naming the conflict, so that ambiguous seed intent is not silently resolved.
5. As an API agent, I want malformed `seed` values (negative, non-integer, boolean, string, out of u64 range) and non-boolean `dry_run` rejected at parse, so that bad payloads never reach generation.
6. As an API agent, I want every committed and dry-run regeneration result to report the effective `seed`, so that I know exactly which candidate ran.
7. As an API agent, I want `dry_run: true` to preview the candidate without changing anything — no undo snapshot, dirty mark, playback stop, marker clear, tracker refresh, summary, or chat-history entry, so that auditioning candidates is side-effect free.
8. As an API agent, I want a dry-run result shaped as `{pattern_id, name, seed, dry_run: true, changed: false, candidate: {melody_onsets, melody_pitches, warnings}}` with `changed` always `false` meaning "document not changed", so that previews are explicit and unambiguous.
9. As an API agent, I want dry-run candidate statistics to reuse the shared melody statistics — melody onsets count only stored pitch notes, `melody_pitches` is sorted distinct MIDI pitches — so that previews cannot disagree with analysis.
10. As an API agent, I want dry-run candidate warnings to use the shipped three-rule warning dialect (empty > single-pitch > sparse, full `pattern <id> (<name>): …` wording), not `analyze_song`'s extra concentrated-onsets category, so that a preview's warnings always equal the warnings a commit with the same inputs returns.
11. As an API agent, I want dry-run and commit to accept the same `seed`, `dry_run`, and `overrides` inputs, apply the same validation errors, and yield the same candidate for the same inputs, so that preview then commit is trustworthy.
12. As an API agent, I want an unknown `pattern_id`, missing chord progression, or invalid params to fail identically on dry-run and commit, so that a preview never succeeds where a commit would refuse.
13. As an API agent, I want the committed regeneration result to keep its existing fields (`pattern_id`, `name`, `keep_seed`, `warnings`, `summary`) and add `seed`, so that existing consumers keep working.
14. As a skill-guided agent, I want guidance to audition candidate seeds with `dry_run`, commit the chosen seed, and know the result is reversible with `undo`, so that fixing a bad pattern is deliberate rather than a one-way gamble.
15. As an API agent, I want every chord entry returned by `get_library` to carry an additive `symbol` string (`<Note><quality>`, sharp-spelled, e.g. `C`, `Am`, `Dm7`), so that chord detail is decoded by one Rust source of truth instead of Python.
16. As an API agent, I want a chord entry's `symbol` to use its explicit `base` when present and otherwise the mask's derived root (last `2` cell, else C), including multi-root and multi-`1` seventh masks, so that symbols match the shared decoder exactly.
17. As an API agent, I want a repeat chord entry's `symbol` to resolve its repeat chain to the eventual mask entry and report that target's decoded symbol (with the target's base), and to be `null` when unresolvable, so that repeat lines can display the real chord.
18. As an API agent, I want `get_library`'s existing fields unchanged and the derived `symbol` computed only at API result encoding, never persisted into song or library files, so that round-trip fidelity and file format are unaffected.
19. As an API agent, I want each pattern in `get_song`'s `document.patterns[]` to carry an additive `chord` string decoded from its lowest-loc chord span (same rule and name as `analyze_song.patterns[].chord`), or `null` when it has no chord spans, so that the CLI `pattern` view needs only its existing single `get_song` call.
20. As an API agent, I want `get_song`'s derived pattern `chord` computed at API encoding only and all other document fields unchanged, so that the song file spelling and `--json` structure stay additive-only.
21. As a CLI user, I want `library chords <id>` to print the full decoded symbol in its existing column (`loc 0 Am 109039090209`) and repeat lines to show `loc 16 repeat -> entry 0 (Am)` only when a symbol resolves, so that progression inspection needs no `--json` piping.
22. As a CLI user, I want a missing or `null` symbol in `library chords` to render `-` on a mask entry line and to omit the repeat parenthetical on a repeat line, with no Python fallback decoding, so that the CLI never becomes a second divergent decoder.
23. As a CLI user, I want `pattern <id>` to append `chord: <symbol>` to its header only when the decoded chord is non-null (`pattern 7 E | 16 steps | chord spans: 1 (loc 0)  chord: E`), so that patterns with no spans keep today's header.
24. As a CLI user, I want a `controls:` line after `timing:` listing every explicit non-null `tone`/`volume`/`gate` override as `<lane> step <n> <control>=<value> …` joined by `; `, lanes in canonical order, steps ascending, controls in `tone`, `volume`, `gate` order, and `-` when none, so that control overrides are visible without `--json`.
25. As a CLI user, I want `controls:` and `stats:` to cover the full pattern regardless of `--from`/`--to`, and an explicitly present value equal to a lane default still listed, so that the footer is a complete override inventory.
26. As a CLI user, I want timing overrides to stay only on the existing `timing:` line, so that "controls" does not duplicate or steal timing overrides.
27. As a CLI user, I want `pattern <id> --json` to continue printing the raw pattern object now carrying `chord`, and `library ... --json` to continue printing the envelope now carrying entry `symbol`s, so that JSON consumers see the same data.
28. As a maintainer, I want no new Python chord decoder and the old root-only helper deleted, so that the shared Rust decoder remains the single algorithm.
29. As a maintainer, I want the generated operation reference updated for `regenerate_pattern` (new seed/dry_run semantics and result shapes), `get_library` (entry `symbol`), and `get_song` (pattern `chord`), with reference-inventory drift tests still guarding every operation, so that documented contracts cannot silently diverge.
30. As a skill-guided agent, I want the shipped `bgmrat-api` skill to document seed previewing/dry-run and the decoded chord/control read fields, so that the workflow guidance matches the shipped API.
31. As a CLI user, I want the CLI command-reference README updated for the new pattern header/controls line and full-symbol library chord detail, so that user-facing docs do not keep describing the removed root-only decoding.

## Implementation Decisions

### Common

- **Additive only; no format or GUI change.** No song/library file-format or
  schema change; derived fields (`symbol`, `chord`) are computed only while
  encoding API results and never serialized into files or round-trip model
  output. No GUI screens, dialogs, shortcuts, or labels change.
- **One-op-per-read stays intact.** CLI `library ...` remains one
  `get_library` call; CLI `pattern <id>` remains one `get_song` call. No new
  CLI subcommands or operations are added; derived data ships on the existing
  reads.
- **Single decoder.** The existing shared Rust chord-symbol decoder is the
  only chord decoder new code calls. Python must not compute chord symbols; the
  interim root-only Python helper is removed.
- **Skill, reference, and README patches travel with their tickets.** Each
  ticket updates the generated operation reference descriptions/examples, the
  shipped `bgmrat-api` skill guidance, and the CLI command-reference README
  (`docs/api/README.md`) for what it changes. The README's `pattern <id>` and
  `library chords <id>` sections currently document the old interim output and
  must be rewritten with the new outputs.
- **Line ceilings.** As in prior waves, operation/API source files touched by
  this spec may grow to 600 lines (explicit exception to the usual 400-line
  ceiling), preferring compact plumbing arms; the Python CLI keeps its
  documented single-file exception. New behaviour belonging to a new concern
  goes in a focused module/function rather than growing unrelated files.

### `regenerate_pattern`: explicit seed and dry-run

- Payload additions to the existing request (`pattern_id` required,
  `keep_seed` optional bool default `false`, `overrides` optional object):
  - `seed`: optional unsigned 64-bit integer. Absent or `null` means derive as
    today (origin seed when the pattern has an origin, else the song generator
    seed; `keep_seed` true reuses that base, false uses `wrapping_add(1)`).
    A non-null value is used verbatim. Negative, non-integer, boolean, string,
    or out-of-u64-range values are rejected at parse with `validation_failed`
    naming `seed`.
  - `dry_run`: optional boolean. Absent or `null` means `false`; any
    non-boolean is rejected at parse naming `dry_run`.
- **Conflict rule.** If `seed` is present and non-null and `keep_seed` is
  present and non-null (including explicit `false` or `true`; `null` counts as
  absent), reject at parse or validation with `validation_failed` naming the
  conflict between `seed` and `keep_seed`; nothing is generated and no
  snapshot/dirty occurs. Presence must be tracked rather than collapsed into
  the default `false`. The error message names both fields and the rule.
- **Effective seed.** Both committed and dry-run results include the top-level
  `seed` field with the effective seed. On commit, the fresh pattern origin
  stores that effective seed (as regeneration already does), so subsequent
  `keep_seed: true` reuses it and `keep_seed: false` continues from `seed + 1`.
  The existing derivation paths remain unchanged when `seed` is absent/null.
- **Commit result** keeps its existing shape plus `seed`:
  `{"pattern_id": <id>, "name": <name>, "seed": <effective>, "keep_seed":
  <bool>, "warnings": [<strings>], "summary": "Regenerated pattern
  \"<name>\""}`. `keep_seed` echoes the effective request boolean (it is
  `false` when omitted/null or when an explicit `seed` was supplied). Commit
  keeps today's mutation behavior: one undo snapshot, dirty mark, playback stop
  for the regenerated pattern, markers cleared, tracker lane refresh, and one
  chat-history summary.
- **Dry-run result** is exactly:
  `{"pattern_id": <id>, "name": <name>, "seed": <effective>, "dry_run": true,
  "changed": false, "candidate": {"melody_onsets": <n>, "melody_pitches":
  [<sorted distinct pitches>], "warnings": [<strings>]}}`.
  - No `summary`, no chat-history entry, no snapshot, no dirty mark, no
    playback stop, no marker clear, no tracker refresh; the live song and view
    state are byte-for-byte untouched.
  - `changed` is always `false` on a dry run — it means "document not
    changed", not "candidate differs from the current pattern".
  - `candidate` statistics reuse the shared melody statistics (onsets are only
    stored melody pitch notes; `melody_pitches` is sorted distinct MIDI
    pitches with the current empty-pool spelling `[]`).
  - `candidate.warnings` reuses the shipped generation warning function and
    exact three-rule strings/precedence (`melody lane empty` > `single-pitch
    melody` > `sparse melody (<n> onsets)` with the `pattern <id> (<name>):`
    prefix). The analysis-only `concentrated melody (all onsets in steps 0-4)`
    category never appears here. A commit with the same inputs returns the
    same `warnings`.
  - Dry-run runs the same preparation and validation as commit (open song,
    known pattern, existing chord progression, valid params after applying
    `overrides`, valid seed derivation); any refusal matches commit's refusal
    code and message.
  - Dry-run and commit accept the existing `overrides` (melo_density,
    melo_use16, melo_lowest_note) identically.
- Operation-reference description for `regenerate_pattern` is updated to state
  the explicit `seed` conflict rule, the `dry_run` result/no-side-effect
  contract, and the effective `seed` field; its response example shows the
  result with `seed`.

### Decoded chord symbols in API reads

- **`get_library` entry `symbol`.** The result keeps its existing
  `{"library": {…}}` shape; every entry object in `library.chords[].entries[]`
  gains `"symbol": <string|null>`, computed at API encoding time only.
  - A mask entry (`notes` present) decodes with the shared decoder using its
    explicit `base` when present, otherwise the mask's derived root (last `2`
    cell, else `0`). Symbols are `<Note><quality>` with sharp-spelled note
    names and the existing quality table (`C`, `Am`, `Dm7`, …).
  - A repeat entry resolves its repeat chain (repeat targets are always earlier
    entries; chained repeats are legal and the resolver follows them) to the
    eventual mask entry and reports that entry's decoded symbol using the
    target's `base`. The resolver is bounded by the entry count so a malformed
    in-memory chain cannot loop; `null` is reserved for malformed entries only
    — an entry with neither `notes` nor `repeat`, a repeat target out of range,
    a cyclic chain, or a missing/invalid mask string. The shared decoder is
    total for every valid `ChordMask`, and validated libraries always resolve,
    so null never appears for valid progressions.
  - No other library family or chord-entry field changes; the field is omitted
    from model/file serialization, so song/library round-trip data and file
    format are unchanged.
- **`get_song` pattern `chord`.** The result keeps its existing
  `{"filename", "dirty", "document"}` shape; every object in
  `document.patterns[]` gains `"chord": <string|null>`, decoded from the
  pattern's lowest-`loc` chord span (`min` by `loc`) using the span's `notes`
  and optional `base`; `null` only when the pattern has no chord spans. The
  shared decoder is total for every stored `ChordMask`, so any pattern with at
  least one span reports a symbol. This is the same value/rule and field name
  as `analyze_song.patterns[].chord`.
  - Computed at API encoding time only; `document.patterns[]`'s other fields
    and every other document section (including embedded `libraries` chord
    entries inside `get_song`) are unchanged.
  - Patterns with multiple spans still show only the first (lowest-loc) decoded
    chord; raw spans remain in `chord_spans`.
- `analyze_song` itself is unchanged. No mutation operation result gains chord
  symbols.

### CLI `library chords <id>`

- Stays on the existing one `get_library` call and existing command selection
  (`library`, `library <family>`, `library <family> <id>`).
- For chord detail:
  - Mask entry line keeps its shape with the full decoded symbol in place of
    the root-only name: `  loc <loc> <symbol> <mask>`, where missing/null
    symbol renders `-` and missing mask renders `-` (existing fallbacks).
  - Repeat entry line: `  loc <loc> repeat -> entry <target>`, followed by
    ` (<symbol>)` only when the Rust-provided symbol for that repeat entry is
    a non-null string; no parenthetical when missing/null.
  - The CLI reads `entry["symbol"]`; missing/null renders `-` (mask) or omits
    the parenthetical (repeat). No Python mask parsing, base/root inference, or
    fallback decoding remains. The interim root-only decoder constants and
    helper are deleted.
- Bare/family library listings and non-chord families are unchanged. `--json`
  continues printing the full successful `get_library` envelope (now carrying
  entry symbols).

### CLI `pattern <id>` header chord and controls footer

- Stays on the existing one `get_song` call and existing slice semantics.
- **Header.** Existing header:
  `pattern <id> <name> | <N> steps | chord spans: <count> (loc <locs>)`.
  When the pattern's `chord` is a non-null string, append
  `  chord: <symbol>` (two spaces before `chord:`) after the spans segment,
  e.g. `pattern 7 E | 16 steps | chord spans: 1 (loc 0)  chord: E`. When
  `chord` is null or missing (typically patterns with no spans), the header is
  unchanged and has no `chord:` segment. Missing/null even with spans renders
  the unchanged header (no invented decode).
- **Controls footer.** Add one new last line after the existing `timing:` line:
  - Lists every explicit, non-null control field (`tone`, `volume`, `gate`) on
    lane cells (`melody`, `bass`, `sub`, `drums`, `reverb`) across the full
    pattern — full-pattern scope regardless of `--from`/`--to`, matching the
    existing `stats:` full-pattern scope.
  - Ordering and shape: one item per lane-step cell that has at least one
    explicit non-null control, lanes in canonical order `melody`, `bass`,
    `sub`, `drums`, `reverb`, steps ascending within a lane; the item is
    `<lane> step <step-number> <control>=<value> ...` with controls in
    `tone`, `volume`, `gate` order; items are joined by `; `.
    Example: `controls: melody step 14 tone=11 volume=6; bass step 0 gate=8`.
  - A control key that is explicitly present with a non-null value is listed
    even when its value equals the lane default (e.g. `tone=11`). Absent/null
    keys are not listed.
  - No explicit overrides → `controls: -`.
  - Timing overrides (`speed`, `meter`, `step`) stay exclusively on the
    existing `timing:` line; the controls line never includes them.
- `stats:` footer stays as shipped (CLI-local lane counts, full-pattern
  scope); no change.
- `--json` for `pattern` continues printing the raw pattern object, which now
  includes the Rust-provided `chord` field from `get_song`.

### Consequent reference and skill patches

- Reference entries updated:
  - `regenerate_pattern`: explicit `seed`/`keep_seed` conflict rule, `dry_run`
    preview shape and no-side-effect contract, effective `seed` on both
    results, warnings list wording unaffected.
  - `get_library`: entries carry an API-only `symbol` (mask entries decoded
    with base/derived root; repeat entries resolve chains; null when
    unresolvable).
  - `get_song`: patterns carry an API-only lowest-span `chord` (null when no
    spans), same rule/name as `analyze_song`.
- Skill (`bgmrat-api`) guidance updated:
  - Regeneration/audit section documents seeking a specific seed via
    `dry_run`, reading `candidate.melody_onsets` / `melody_pitches` /
    `warnings`, committing the chosen `seed`, and undo/redo as the safety net.
  - Reads section documents that `library chords <id>` shows full decoded
    symbols (entries and repeats) and `pattern <id>` shows its decoded header
    chord and explicit control overrides.
- CLI command-reference README (`docs/api/README.md`) updated for both changed
  views with new golden examples:
  - `pattern <id>`: header `  chord: <symbol>` segment (omitted when null) and
    the last `controls:` line format/order/full-pattern scope/`-` when none;
    `timing:` remains timing-only; `--json` remains the raw pattern object
    carrying `chord`.
  - `library chords <id>`: full decoded symbol in the entry line and repeat
    target `(symbol)`; delete the interim root-only decoding paragraph and the
    one-level-only repeat caveat; state missing/null renders `-` for mask
    entries and omits the repeat parenthetical; `--json` carries entry
    `symbol`s.

## Testing Decisions

- Tests assert observable behaviour through existing seams only:
  - operation execution against a real app (results, song equality, undo/redo
    stacks, dirty flag, playback/marker/tracker state, summary/chat-history
    recording) for regeneration;
  - API parse/validation, result encoding, wire envelopes, and reference /
    operation-inventory drift tests for the new fields and descriptions;
  - Python CLI behaviour through the existing injected transport/`run_cli`
    harness, with exact-output golden assertions for the two changed views.
- No new test seams, no live network, no fixed ports, no source-text
  assertions. Expected symbols, warnings, and counts in tests are hand-written
  values, never recomputed by calling the code under test.
- **`regenerate_pattern` tests cover:**
  - parse: valid explicit `seed`; negative/float/string/bool/out-of-range
    `seed` rejected naming `seed`; `seed` with non-null `keep_seed` (`true`
    and explicit `false`) rejected naming the conflict; `seed` with
    `keep_seed: null` or absent accepted; non-boolean `dry_run` rejected;
    `dry_run` absent/null defaults false; existing `pattern_id`/`overrides`
    parsing unchanged.
  - commit with explicit `seed`: committed pattern matches a regeneration at
    that seed (stored origin seed equals the explicit seed), result carries
    effective `seed` plus existing fields, one snapshot/dirty, warnings use
    the three shipped rules; explicit seed `18446744073709551615` (u64::MAX)
    is accepted, used verbatim, stored, and a subsequent `keep_seed: false`
    wraps to `0`.
  - derived paths unchanged: `keep_seed: true` reuses origin/generator seed;
    `keep_seed: false` advances origin seed by one (wrapping behavior intact
    at the u64 boundary); pattern without origin falls back to the song
    generator seed.
  - dry run: result shape exactly matches the contract (`dry_run: true`,
    `changed: false`, `seed`, `candidate` stats/warnings, no summary); song
    byte-identical, undo and redo stacks untouched, dirty flag unchanged,
    playback still running / markers and tracker untouched, no chat-history
    entry; invalid pattern/chord/params fail with the same code/message as
    commit.
  - preview equality: dry-run candidate stats, warnings, and `seed` equal the
    committed result's warnings and the resulting pattern's melody statistics
    for the same inputs — including explicit `seed` plus `overrides` previewed
    with `dry_run: true` then committed with the same seed/overrides — and a
    healthy 4+ onset melody whose onsets all land in steps 0–4 yields empty
    candidate warnings (not the analysis-only concentrated category).
  - reference drift: update existing reference expectations; new description
    mentions `seed`, `dry_run`, and effective `seed`.
- **Chord read tests cover:**
  - `get_library` entry `symbol` for mask entries: C, Am, Dm7 (multi-`1`),
    explicit `base` override, multi-root mask (last `2`), sharp accidental
    root, unmatched interval set (empty quality); repeat entries resolving
    one-level and chained repeats (including target with explicit `base`);
    malformed-entry null triggers (missing `notes`/`repeat`, out-of-range
    repeat target, cyclic chain terminated by the bound); all other library
    fields and families unchanged; library round-trip/file serialization does
    not gain the derived field.
  - `get_song` document pattern `chord`: lowest-`loc` span chosen even when
    stored spans are out of order, explicit span `base` honored, null only
    when there are no spans (every stored span decodes, including an
    all-zero mask), multiple spans still decode the lowest only; all other
    document fields unchanged; pattern serialization/file format does not gain
    the derived field; reference description updated.
  - CLI `library chords <id>`: exact-output golden for mask entries showing
    full symbols and repeats showing target symbols; repeat parenthetical
    omitted when symbol is null/missing; missing/null mask symbol renders `-`;
    fixtures carry Rust-provided `symbol` and the CLI never re-derives a root
    from raw masks (a fixture omitting `symbol` renders `-` even when its mask
    has a root cell); unknown id/JSON behaviour unchanged; other families
    unchanged.
  - CLI `pattern <id>`: exact-output golden with header `chord:` segment
    present and omitted (null/missing chord or no spans), controls line
    ordering across lanes/steps/controls, multiple controls on one cell,
    explicit value equal to a default still listed, `-` when none, slice
    `--from/--to` affects only the grid/timing while `stats:` and `controls:`
    stay full-pattern; `timing:` still lists only speed/meter/step overrides;
    `--json` includes the pattern's `chord`.
- **Docs checks:** operation-reference inventory tests cover the updated
  descriptions; the CLI command-reference README examples match the new
  rendered output (reviewed against the golden tests); existing Python CLI
  suites (`python -B docs/api/tests/test_*.py`) and Rust tests remain green.

## Out of Scope

- R9 slot-level variation / arrangement overrides — still blocked on a
  file-format decision.
- Strict 10-step live acceptance replay — follow-up verification after these
  changes land and a release build is cut; no code changes required by this
  spec beyond the behaviours above.
- Optional standalone whole-view C6 golden sweep for unchanged `song` /
  `patterns` / other views — exact-output goldens are added only for the two
  changed views (`library chords <id>`, `pattern <id>`).
- Full BPM/duration fields in `song` (superseded by the wave-1 one-op-per-read
  ruling — duration comes from `get_song_duration`, tempo from `generator`).
- GUI transport duration display, GUI library chord label reuse, and any GUI
  surface.
- Extending `analyze_song` or adding chord `symbol`s to embedded `libraries`
  inside `get_song`, or to mutation results.
- Python-side chord decoding or any second decoder.
- Ticket breakdown and blocking edges — produced afterward by `to-tickets`.

## Further Notes

- The recommendations document's example listed `tone=11` as if it were
  non-default; this spec resolves the meaning: any explicitly present non-null
  `tone`/`volume`/`gate` key is listed, even when its value equals a lane
  default.
- The recommendations document sketched dry-run candidate warnings as loosely
  "R2 stats/warnings"; this spec pins the dialect to the shipped three-rule
  warnings so a preview always equals the commit's own `warnings`, while
  `analyze_song`'s concentrated-onsets category stays analysis-only.
- The repeat chain resolution rule matches the existing span resolution rule
  (repeat targets are earlier entries; chained repeats resolve to the first
  mask entry) and uses the shared sorted-interval decoder already proven for
  explicit base, multi-root, and multi-`1` seventh masks.
- Grilling settled the `seed`/`keep_seed` conflict rejection, dry-run result
  shape/dialect, Rust-side API field placement, CLI display contract, and test
  seams/golden scope. Ticket granularity and blocking edges are deliberately
  left to the subsequent `to-tickets` step.
