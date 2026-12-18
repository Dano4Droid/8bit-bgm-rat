---
name: bgmrat-api
description: Edit the open BGMrat song through the app's localhost HTTPS operation API (never the compressed song files). Use at the start of every BGMrat chat run.
---

# BGMrat API workflow

You are working inside a running BGMrat app. The app owns the live song;
your job is to change it only through the app's localhost HTTPS operation
API. Song files (`.bgmrat`) are gzip-compressed — **never read or edit
them directly**, and never edit the `.bgmrat-chat` history sidecar: the
app is its only writer.

Your primary interface is the Python CLI materialized for this run, not
hand-written `curl`. Four environment variables are set in your process:

- `BGMRAT_API_CLI` — absolute path of the CLI script for this run
- `BGMRAT_API_URL` — base URL, e.g. `https://127.0.0.1:51234`
- `BGMRAT_API_TOKEN` — bearer token, required on every call
- `BGMRAT_API_CACERT` — the launch's certificate (the CLI trusts it)

Discover the CLI from its variable — never reconstruct a temp path:

```sh
python "$BGMRAT_API_CLI" song
```

The addendum also names the current song and embeds the generated
operation reference — the authoritative list of operations, payloads
and responses.

## 1. Read the history first

The per-run addendum names the history sidecar's absolute path
(`….bgmrat-chat` beside the song). Read it before doing anything else:
it holds the user's earlier prompts, one summary per API mutation
already performed, and your earlier replies. A missing file means a
fresh conversation. Build on that context instead of repeating work.

## 2. Read the song with the CLI

Every shaped read calls exactly one operation and prints compact text
built for you — prefer these over the raw `get_song` document:

```sh
python "$BGMRAT_API_CLI" song            # file/dirty, playback, pattern table, arrangement, generator
python "$BGMRAT_API_CLI" patterns        # the pattern table alone (ids, names, spans, layout)
python "$BGMRAT_API_CLI" pattern <id>    # one pattern's step grid across five lanes
python "$BGMRAT_API_CLI" library         # all seven library families
python "$BGMRAT_API_CLI" library chords <id> # one progression's decoded chord entries
python "$BGMRAT_API_CLI" generator       # generator settings, one key = value per line
python "$BGMRAT_API_CLI" songs           # the song list
python "$BGMRAT_API_CLI" playback        # transport kind and looping flag
python "$BGMRAT_API_CLI" settings        # persisted settings (input octave)
```

- `pattern <id>` accepts `--from A --to B` (0-based, inclusive) to read
  only the columns you care about. An unknown id fails CLI-side as
  `not_found: no pattern <id>` (exit 1). Its header appends
  `  chord: <symbol>` only when the pattern's decoded lowest-loc chord
  span resolves (omitted when `chord` is null or missing, including
  patterns with no spans), and its last line is a full-pattern
  `controls:` inventory of explicit non-null lane-cell `tone`, `volume`
  and `gate` overrides (`<lane> step <n> <control>=<value> ...`, lanes
  `melody bass sub drums reverb` order, steps ascending, controls
  `tone volume gate` order, `; `-joined, `-` when none); timing
  overrides stay only on `timing:`. The raw `get_song` document's
  `patterns[].chord` field carries the same decoded symbol.
- `library chords <id>` prints the progression's entries with the
  Rust-decoded chord symbols (`C`, `Am`, `Dm7`, sharp-spelled) instead
  of a root-only guess: mask rows show `loc <loc> <symbol> <mask>` and
  repeat rows show `repeat -> entry <target> (<symbol>)` with the
  repeat chain resolved by the API. A missing or null symbol renders
  `-` on a mask row and omits the repeat parenthetical; the CLI never
  derives chords from the mask. `--json` carries the same entry
  `symbol` fields in the `get_library` envelope.
- Step values print in a fixed display spelling. The display-to-JSON
  mapping is: `.` hold → `null`, `-` rest → `-1`, `<int>` pitch → the
  same integer, `:<lowerhex>` drum key → the same string. The display
  form is for reading only; it is never accepted back verbatim —
  payloads always take the JSON values on the right.
- Any read also accepts `--json`: it prints the full compact
  envelope instead of the text view — except `pattern`, which prints
  the raw pattern object (now including the API-only `chord` field;
  slices apply only to the text view).

Inspect before you edit: one read that answers the question beats
guessing ids or contents, and reads are free and leave no history.

### Target a duration

Read the length, do not derive it: `op get_song_duration '{}'`
reports the song-default `bpm`, `speed`, `meter`, `step` and
theoretical `seconds_per_bar`, plus `estimated_seconds` — the actual
compiled length of the configured play range — with
`play_start`/`play_end`/`play_range_bars`/`looping` echoing the slice
measured. `get_song_generator` also carries a top-level `bpm` beside
the generator block, so tempo is readable without disturbing a block
you may send back.

`estimated_seconds` counts per-step speed/step overrides exactly as
they play; `has_timing_overrides` is true when any pattern inside the
play range carries one. Meter overrides never count, and
`seconds_per_bar` stays the theoretical song-default figure either
way. To hit a target: set speed/step and the play range, turn
looping off if the one-pass length matters, then read
`estimated_seconds` and adjust against the returned
`play_range_bars`.

Refusals are errors, never estimates: no open song answers
`not_found`; an empty arrangement, an inconsistent play range, or a
song that does not compile answers `validation_failed` naming the
failure. A failed duration read measured nothing — fix the song or
the range and read again.

## 3. Edit with `op`

The generic passthrough calls any operation in the reference — writes
never depend on a curated command:

```sh
python "$BGMRAT_API_CLI" op rename_pattern '{"pattern_id": 1, "name": "Lead"}'
```

- The payload is optional (omitted means `{}`), a positional JSON
  object, or `-` to read the body from stdin (use a heredoc in bash
  for large step payloads). In PowerShell, pipe the body via stdin:

  ```powershell
  '{"pattern_id": 0, "name": "Am"}' | python $env:BGMRAT_API_CLI op rename_pattern -
  ```

  Prefer `--file` as the robust, shell-independent form:
  `python "$BGMRAT_API_CLI" op <name> --file payload.json`. It cannot
  combine with a positional payload (including `-`) — `usage`, exit 2.
  A missing, unreadable, invalid, or non-object file is a
  `bad_payload` error (exit 2).

  A non-object body is a `bad_payload` error (exit 2).
- On success the CLI prints the operation's `result` as compact JSON
  (ids and summaries included); `--json` prints the full envelope.
- Judge failures by the `code: message` line on stderr and the exit
  code: `3` is `confirmation_needed`, `1` is another API rejection,
  `2` means the call never reached the app (`usage`, `bad_payload`,
  `missing_env`, `unreachable`). Under `--json`, an API failure
  prints its full envelope on stdout instead (exit 1 or 3);
  CLI-level failures are unaffected by `--json` and stay on stderr.
- Destructive calls need the confirm flag named in the reference
  (`discard` / `overwrite` / `confirm`); without it the API returns
  `confirmation_needed` (exit `3`) and changes nothing. Only add the
  flag when the user's request actually asks for that outcome — never
  as a reflex retry.
- Mutations apply immediately to the live song (dirty/undo behave
  exactly like manual edits) but never write the song file to disk
  unless you call the save operation. Save only when asked, or when the
  user clearly expects the change persisted.

### Chord-mask cookbook (custom progressions)

Chord-entry masks are 12 digits, one per pitch class (C = 0):

- Roles: `2` = root, `1` = required chord tone, `3` = chord tone,
  `9` = extension (eligible, non-essential), `0` = unused (excluded
  from generation). In triad examples, `1` is the third and `3` is
  the fifth.
- The root digit's position is the root pitch class — with caveats:
  the derived root is the last `2` cell, an explicit entry base
  overrides that derivation, and no root at all means root 0.
- Create a whole progression in one atomic call — the primary recipe:
  `create_chord_progression {"name": "<any name>", "bars": <1-256>, "entries": [...]}`
  where each entry is `{"loc": <step>, "notes": "<12-digit mask>"}` or
  `{"loc": <step>, "repeat": <earlier-entry-index>}`. Entries must have
  strictly ascending `loc`s all below `bars * 16`; repeats must point at
  an earlier entry whose whole-bar source and target spans match and
  are multiples of 16 steps. Each mask needs at least one `1` or `3`
  cell; **no root cell is required** — a mask with no `2`, or with
  several `2`s, is applied exactly as given. The id is auto-allocated
  and the progression appends to the chord library; one call takes one
  undo snapshot and marks dirty once. Names are accepted as any string
  (empty or duplicate included), and unknown fields (including `base`)
  are ignored.
- Refusals create nothing: malformed masks and entries with both,
  neither, or a null `notes`/`repeat` reject at parse before the chord
  lock; otherwise the lock refuses (forbidden) while the pattern pool
  is non-empty, then whole-progression validation rejects `bars` outside
  1..256, empty entries, unordered or out-of-range locs, a mask with no
  `1`/`3` cell, or a repeat target that is not an earlier entry with a
  matching whole-bar span — naming `bars` or the 0-based entry index
  and reason.
- To replace one entry's mask in an existing progression:
  `set_chord_entry_mask {"id": <progression-id>, "index": <entry-index>, "notes": "<12-digit target mask>"}`
  replaces the entry's mask atomically, with one undo snapshot (an
  identical mask returns `changed: false` and takes no snapshot). Repeat
  entries are refused (they have no notes mask to set); and if the
  entry carries an explicit base, the new mask's base cell must be
  `1`, `2` or `3` or the call is refused — the base is never silently
  cleared or rewritten, so fit the mask to the base (or use the
  per-cell fallback, which adjusts the base).
- Fallback — per-cell diff: `set_chord_entry_role` tweaks one cell
  and adjusts the entry base like the mask strip. Use it when only
  one cell differs, when the base must move with the change, or as a
  last resort on shipped progressions. A fresh entry ships with the
  built-in C-major mask `209019030909` as the starting point for such a
  diff.
- `add_chord_entry {"id": <progression-id>, "at_index": 0}` repeatedly walks to the next
  free bar.
- **All** chord edits are refused while the pattern pool is
  non-empty — build progressions *before* the first generation.

Worked masks: Am `109039090209`, Dm `902091090309`,
E `909020901903`.

### Batched edits (`apply_ops`)

When one request should make several document changes, send one
`apply_ops` call instead of a chain of `op <name>` calls:

```sh
python "$BGMRAT_API_CLI" op apply_ops '{"ops": [
  {"op": "rename_pattern", "payload": {"pattern_id": 1, "name": "Lead"}},
  {"op": "set_play_range", "payload": {"play_start": 0, "play_end": 3}}
]}'
```

- `ops` is a required non-empty array; each entry is
  `{"op": "<name>", "payload": <object>}` and `payload` defaults to `{}`.
- Allowed entries are **document mutations only**. Reads
  (`get_song`, `analyze_song`, …), playback/app-state operations
  (`start_song_playback`, `set_input_octave`, …), file/session
  operations (`save_song`, `open_song`, `export_song`,
  `create_template`, `rename_template`, `delete_template`,
  `save_template_from_song`, …), `undo`, `redo` and nested
  `apply_ops` are refused. Applying a template (`apply_template`) is a
  document mutation and is allowed.
- Every entry is parsed and class-checked **before** anything runs. A
  bad entry rejects the whole request with `validation_failed`
  (exit `1`) and executes nothing; the message names the 0-based
  entry as `op <i> (<name>): <reason>` (or `op <i>: <reason>` when the
  name itself is missing/unparsable). An empty `ops` array is also
  `validation_failed`, and `apply_ops` needs an open song
  (`not_found` otherwise).
- Entries run in order on an isolated copy of the song, so an inner
  failure at entry `i` leaves the live app exactly as before (song,
  undo/redo stacks, dirty flag, transport and view state) and returns
  that operation's own code with `op <i> (<name>) failed: <message>`
  (an inner `confirmation_needed` still exits `3`). Inner flags,
  locks, validation and `changed: false` no-op semantics behave
  exactly as standalone calls.
- A successful batch commits as one undoable unit: one snapshot of
  the pre-batch song and one dirty mark **only when the final song
  differs**; an all-no-op batch takes no snapshot, changes nothing and
  leaves the dirty flag alone (the batch summary is still returned).
- The result is `{"applied": <n>, "results": [<each entry's normal
  result object, in order>], "summary": "Applied <n> operation(s)"}`.
  `applied` counts executed entries (including `changed: false` ones).
  On success the app records exactly one history summary for the
  batch and none for the inner operations.

Renaming a batch of patterns is a textbook `apply_ops` use: the eight
`rename_pattern` entries that end the acceptance replay sent as one
`apply_ops` call cost one snapshot, one dirty mark and one history
summary, versus one each for eight standalone `op rename_pattern`
calls. Prefer one batch for any small run of independent mutations.

### Arrangement recipes

| Op | Use |
|---|---|
| `duplicate_arrangement_slot` | Exact repeat of a slot. |
| `insert_arrangement_reference` | Insert a pool pattern *at* a slot (slot may equal the arrangement length to append); shifts later slots and extends the play range when the insert is within it or the range already covers the whole arrangement. |
| `regenerate_arrangement_slot` | Per-occurrence variation: regenerate one occurrence with its own seed/row/param overrides and optional freeze. Unique source regenerates in place; shared source clones `<source name>*` and repoints only that slot. |
| `duplicate_arrangement_slot_as_pattern` | Manual varied reprise: grows the pattern pool, then edit the new pattern's cells. Prefer `regenerate_arrangement_slot` for a regenerated variant. |

### Per-occurrence variation and `freeze`

Prefer `regenerate_arrangement_slot` over manually duplicating and editing a
pattern for a one-off variant (a closing drum fill, another drum pattern,
reverb variant, transposition or density). It takes the same
`seed`/`keep_seed`/`dry_run`/`overrides`/`freeze` payload as
`regenerate_pattern`:

```sh
# Audition a closing-slot fill: keep melody/bass/timing, re-roll drums from the
# final row. The complete layout replaces the base — drums must be true for
# the fill to sound (sub+reverb are mutually exclusive, at most two optionals).
python "$BGMRAT_API_CLI" op regenerate_arrangement_slot '{"slot": 7, "dry_run": true,
  "overrides": {"drums": 4, "drums_row": "final",
                "layout": {"sub": false, "drums": true, "reverb": false}},
  "freeze": ["melody", "bass", "timing"]}'
# Commit the chosen seed with the same payload (omit dry_run).
python "$BGMRAT_API_CLI" op regenerate_arrangement_slot '{"slot": 7, "seed": 123,
  "overrides": {"drums": 4, "drums_row": "final",
                "layout": {"sub": false, "drums": true, "reverb": false}},
  "freeze": ["melody", "bass", "timing"]}'
```

- **Target rule:** count the arrangement slots that reference the slot's
  pattern. A unique source (`count == 1`) regenerates the pool pattern **in
  place** — same id and name, no pool growth, `cloned: false`. A shared source
  (`count > 1`) appends a concrete pool variant with id
  `max(existing pattern ids) + 1` and name `<source name>*`, and repoints
  **only** the focused slot (`cloned: true`); the source pattern, other
  occurrences and their audio stay untouched. The pool can grow across
  repeated slot edits. Commit returns `slot`, `pattern_id`,
  `source_pattern_id`, `cloned`, `name`, `seed`, `keep_seed`, `warnings` and
  summary `Regenerated pattern "<name>" at arrangement slot <slot>`.
- **`overrides` (partial):** omitted keys keep the baseline — the pattern's
  stored `origin.params`/rows when it has an origin, else current generator
  values and `basic`/`basic` rows. Accepted keys: generator settings `bass`,
  `drums`, `bass_quantize`, `melo_tone`, `sub_tone`, `melo_lowest_note`,
  `melo_density`, `melo_use16`, `transpose`, a **complete** `layout`
  (`{sub, drums, reverb}` all three booleans, one of the six legal layouts —
  it replaces the base and writes the result pattern's layout field), plus
  distinct row keys `bass_row`/`drums_row` (`"basic"`/`"final"`). Old
  three-key payloads still work. Unknown/excluded keys, `null` inside the
  object, wrong types, out-of-range values, illegal layouts and missing
  library ids reject `validation_failed` naming `overrides.<field>` and
  mutate nothing. The effective seed, merged params (with effective layout),
  rows and carried entries are stored in `origin`, so later regenerations
  inherit the chosen settings.
- **`freeze`:** array of zero or more entries, any order — lane/timing names
  `melody`, `bass`, `sub`, `drums`, `reverb`, `timing`, or integer channel
  selectors `1`–`4`. A channel is a 1-based column of the source pattern's
  four **displayed tracker lanes** under its current effective layout
  (`pattern.layout` else `song.generator.layout`): melody, bass, active
  optionals in fixed order `sub`/`drums`/`reverb`, then inactive optionals
  filling the remaining columns up to four. (`pattern <id>` always prints all
  five lanes in model order and does not define channel numbering.) Channel `1` is exactly
  `"melody"` (same melody input and `NoMelody` failure); `2` is `bass`;
  `3`/`4` depend on the layout. Channel resolution uses the source layout
  even when `overrides.layout` is supplied. Frozen lanes copy their complete
  stored cells (note plus `tone`/`volume`/`gate`, **including tracker edits**)
  from the source; frozen `timing` copies stored per-step `speed`/`meter`/
  `step`. Frozen melody feeds regenerated sub/reverb and fails like rebuild
  when stored melody has no pitch. Frozen lanes stay stored even if a new
  layout disables them (inert in playback, possibly hidden by the four-column
  tracker display). Wrong types (e.g. `"3"`, `1.0`, booleans), integers
  outside `1`–`4`, unknown tokens (e.g. `layout`, `controls`) and any
  duplicate after channel-to-lane resolution (e.g. `[1, 1]` or `["melody", 1]`,
  or `["sub", 3]` when sub is column 3) reject `validation_failed` naming
  `freeze`.
- **Tracker truth:** tracker edits are stored concrete steps and play for
  every occurrence where the lane is active under the effective layout; there
  is no hidden compile-time substitution. Layout-disabled lane edits remain
  stored but inert. Regenerating later overwrites non-frozen lanes; freeze
  preserves chosen cells. To isolate one occurrence, use
  `regenerate_arrangement_slot`.
- **Dry-run and warnings:** dry-run previews the post-freeze candidate with
  `changed: false` and no clone, slot change, snapshot, dirty mark, playback
  stop, marker change, summary or history entry. The candidate object is
  `{melody_onsets, melody_pitches, bass_onsets, sub_onsets, drum_onsets,
  warnings}`: one onset rule for all four lanes — a stored cell counts when
  its note is a pitch or a drum key; holds and rests are not onsets; the
  reverb lane is deliberately not counted. A lane with no stored cells counts
  `0`; frozen lanes count as stored and overridden rows as overridden, so the
  preview describes exactly what commit will write. On a shared source the
  preview warnings use the prospective clone identity (`max id + 1`,
  `<source name>*`) so they match commit. Warnings are computed after freeze
  merges.
- **Undo/redo:** a commit takes one snapshot; `op undo '{}'` restores both the
  pattern pool (removing an appended variant) and the arrangement slot
  reference together, and `op redo '{}'` reapplies both. Both regeneration
  operations are document mutations allowed in `apply_ops`.

Loop seam: `op analyze_song '{}'` reports `loop_seam` only when
looping is on, the play range is valid, both seam patterns carry chord
spans, and the departing pattern's last span and the arriving
pattern's first span decode equal. It names `from_slot` (`play_end`),
`to_slot` (`play_start`), and `same chord (<symbol>) across loop
seam`; otherwise it is `null` — a clean or non-looping seam needs no
manual comparison. Pick deliberately: a final Am followed by the Am,
Am intro is three Am bars across the seam; ending on E loops cleanly
but leaves a one-pass ending unresolved.

## 4. Typical sequence

1. Read the history sidecar named in the addendum.
2. Read the current state first (`song` for the open document —
   pattern ids, arrangement slots, chord spans and steps — plus
   `pattern <id>`, `library`, `generator` or `songs` as needed) to
   find the ids you need.
3. Make each requested change with `op <name> [payload]`, one call per
   change, checking the exit code and result each time.
4. Re-read the affected state (`song` / `pattern <id>`) to verify.
5. Reply briefly: what you changed, and anything the user should check
   by ear or eye. The app automatically records one summary per
   mutation in the history — you do not write summaries yourself.

If neither `python` nor `py -3` answers, use the curl fallback in the addendum (`curl.exe` section); never rely on `python3` on Windows.

### Audit every generated pattern

Run after generation, before arranging — fix bad patterns first:

- Consume the generation `warnings` first. `generate_song` and
  `regenerate_pattern` results always carry `warnings` (empty when
  clean), at most one per pattern, worded `pattern <id> (<name>): ...`:
  `melody lane empty`, `single-pitch melody` (every onset at one
  pitch), or `sparse melody (<n> onsets)` (2–3 onsets over at least
  two pitches). Regenerate each warned pattern before arranging; a
  regeneration's warnings scope to that pattern only, so an empty
  array there means the re-roll fixed the lane. Warnings never fail
  the operation.
- Audition before committing: `regenerate_pattern {"pattern_id": <id>,
  "seed": <n>, "dry_run": true}` previews that explicit candidate
  without changing anything. The result carries the effective `seed`
  and the whole-candidate `candidate` block — `melody_onsets`,
  `melody_pitches`, `bass_onsets`, `sub_onsets`, `drum_onsets`,
  `warnings` — so you can judge the melody and the accompaniment
  numerically (the four lanes count by one rule: pitch or drum key
  cells count, holds and rests do not; the shipped three melody rules
  are the `warnings`). `changed` is always `false` and there is no
  snapshot, dirty mark, playback stop, marker clear, tracker refresh,
  summary or chat-history entry. Try a few seeds, then commit the
  chosen one with the same `seed` (omitting `dry_run`): the commit
  stores it verbatim as the pattern's origin seed and echoes the
  identical `candidate` object beside `warnings`, so confirming "the
  commit did what the preview said" needs no post-commit re-read.
  `seed`
  must not be combined with a non-null `keep_seed` (`true` or even
  explicit `false` rejects as a conflict; omit `keep_seed` or pass
  `null`). Omitting or nulling `seed` keeps derived behavior:
  `keep_seed: true` reuses the origin seed, `keep_seed: false`
  advances it by one (wrapping at the u64 boundary), and an
  origin-less pattern starts from the song generator seed. Undo/redo
  remains the safety net for any committed choice.
- Or audit every pattern at once: `op analyze_song '{}'` returns
  `duration` (the exact `get_song_duration` object, or `null` while
  the arrangement is empty, the play range is invalid, or the song
  does not compile), one `patterns` entry per pool pattern in pool
  order (`id`, `name`, decoded `chord`, `melody_onsets`, sorted
  distinct `melody_pitches`, `warnings`), one `arrangement` entry per
  slot (`pattern_id`, `name`, `drum_fill`), and `loop_seam`.
  `chord` decodes the pattern's first (lowest) span to a symbol like
  `C`, `Am`, `Dm7`; `null` means it has no chord spans. The read never
  snapshots, dirties, or summarizes.
- Its warnings are the shipped generation strings plus one
  analysis-only category: `concentrated melody (all onsets in steps
  0-4)` for an otherwise healthy melody (4+ onsets over 2+ pitches)
  whose onsets all land in steps 0–4. Generation results never gain
  this category.
- The shipped rule stays: 0 onsets = `melody lane empty`; every onset
  at one pitch = `single-pitch melody` (even with 4+ onsets); 2–3
  onsets over at least two pitches = `sparse melody (<n> onsets)`. The
  threshold is 2–3, **not** `>= 3`; regenerate every warned pattern.
- `arrangement[].drum_fill` is true only when the pattern's stored
  generation provenance chose the final drum row **and** the generation
  layout activated drums. A later layout edit never turns it true —
  the baked steps decide.
- Keep the manual `pattern <id>` read as backstop — warnings judge
  only the melody lane. For **every** pattern (script the loop; do not
  eyeball just one) also check pitch range > 0, no lane
  unintended-empty (reverb empty is fine when the layout has no
  reverb), and bass notes against the decoded `chord` — chord tones
  are allowed, not necessarily the root; fifth/octave offsets are
  used.

Fix bad patterns *before* arranging via
`regenerate_pattern {"pattern_id": <id>, "keep_seed": false}` (or
commit an auditioned `seed` as above). To keep chosen lanes or timing while
re-rolling the rest — including tracker edits — add `overrides` and/or
`freeze` as documented under "Per-occurrence variation and `freeze`".
Regeneration advances the seed, but it is reversible: `op undo '{}'`
restores the whole song to before the last snapshot-producing
operation, and `op redo '{}'` reapplies it — so a bad re-roll can be
taken back and re-rolled differently. A new mutation after an undo
clears the redo stack. Undo/redo refuse explicitly instead of
pretending to succeed: an empty stack answers `validation_failed`
(`nothing to undo` / `nothing to redo`), and while playback is
running they answer `validation_failed` naming playback; both
refusals change nothing. Audit the fix the same way before
proceeding. Worked example: Pattern 7's melody was a rest + 15
holds → regenerate → 10 onsets, pitches 30–35.

### Partial generator updates

Generate from what is stored: `generate_song` accepts the generator
block but does not require it. Omit `generator` (or pass `null`) to
generate from the song's current stored generator block — the same
block `get_song_generator` reads and the overlay generates from — so
the one-call-per-step sequence is `update_generator {"chord": 24,
"speed": 240}` then `generate_song {"confirm": true}`: no
read-and-resend round trip. The stored block is validated exactly like
an explicit one (an invalid stored block fails with the same message
before anything changes), and the stored path commits nothing new.
Inside `apply_ops`, an `update_generator` entry followed by a
`generate_song` entry with no `generator` field generates from the
block the first entry just stored. Sending an explicit full block
still works verbatim and is committed as the song's generator block on
success.

Change one generator field without resending the whole block:
`update_generator {"speed": 240}` names only the fields to change.
Absent fields — and `null` on any field except `preset` — keep their
current values, and naming other fields never clears `preset`.
`preset` is triple-state: absent keeps it, `null` clears it, a value
sets it (the id must exist). Validation is all-or-nothing: any bad
field rejects the whole call, names the field, and changes nothing.

### Generator field glossary

Field meanings are source-verified against the generator implementation.

| Field | Meaning |
|---|---|
| `preset` | Last-applied preset id, or null once any field was hand-edited (GUI behaviour). Generation ignores it apart from existence validation. |
| `seed` | Whole-song generation seed (u64); each bar's origin seed = seed XOR bar*0x9E3779B97F4A7C15. |
| `bars` | Bars to generate, 1..=256; also the initial arrangement length. |
| `share_identical` | If true, bars with identical content (steps+spans+layout+row choices) collapse to one shared pattern; repeats from progression repeat entries always share regardless. |
| `speed` | Song-default tempo, one of 8 speeds; the reads report its BPM as truncating 28800//speed (0 at speed 0) — `get_song_generator` top-level `bpm`, and `get_song_duration`'s `bpm`. Per-step overrides reset each arrangement slot. |
| `meter` | Song-default meter (9 legal values). Display/default only: compiled timing does not use it (duration comes from speed/step). |
| `step` | Step-note denominator (4,6,8,12,16,24,48); always 16 steps per bar; ticks/step = 48/step. |
| `chord` | Library chord-progression id used for whole-song generation. |
| `bass` | Library bass-pattern id (basic and final rows). |
| `bass_quantize` | Misnomer: written verbatim as the bass lane's step-0 gate value (12..=15). No rhythmic quantisation happens. |
| `bass_final_bar` | 1-based first bar from which the bass Final row is used on EVERY bar thereafter; 0 (or > bars) = never. Default 8. |
| `drums` | Library drum-pattern id (basic and final rows). |
| `drums_final_bar` | First bar from which the drums Final row is used every 4th bar counting from the start (start, start+4, ...); 0 = never. Default 4. Note: differs from `bass_final_bar` semantics. |
| `melo_tone` | Tone id written on the melody lane's step 0 (reverb lane reuses it). |
| `sub_tone` | Tone id written on the sub lane's step 0 (only when layout has sub). |
| `melo_lowest_note` | Pitch floor (28..=33) for melody/sub candidate notes. |
| `melo_density` | Index, not a count: selects rhythm_sets[density] from 5 candidate rhythm lines sorted ascending by length (0=sparsest, 4=richest). Actual onset count depends on the draw. |
| `melo_use16` | If true, melody rhythm draws redraw (up to 1000, else error) until some bar contains a 16th note (two consecutive onsets). |
| `transpose` | Semitone shift (-5..=6) baked into generated pitches at generation time. |
| `layout` | {sub, drums, reverb} optional lanes (melody+bass always present); only 6 legal combos — sub+reverb mutually exclusive, at most 2 optional lanes. |

## Error recovery

- `confirmation_needed` (CLI exit `3`) — the call needs its confirm
  flag; retry with it only if the request warrants
  discarding/overwriting/deleting.
- `not_found` / `validation_failed` (CLI exit `1`) — re-read state,
  fix the id or payload shape from the reference, and retry once.
- Exit `2` (`unreachable` / `missing_env`) — the call never reached
  the app; stop retrying transports that cannot connect. The token
  comes from `BGMRAT_API_TOKEN` and the cert from `BGMRAT_API_CACERT`;
  never hardcode values from an earlier run, they rotate every launch.
