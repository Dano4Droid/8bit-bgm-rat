Status: ready-for-agent

# Derived Song Cache and KISS Cleanups

## Problem Statement

Several pieces of the same song are recomputed, copied, or re-encoded over and
over, and the remaining KISS findings duplicate rules across layers:

- **Derived facts are rebuilt every frame.** While the transport, a transient
  message, or a chat run keeps the app animating, every frame recomputes the
  Song page's play-range duration (by compiling the whole song), the full song
  analysis (which measures duration again, scans every pattern for melody stats
  and warnings, and scans arrangement slots), the loop-seam warning, and both
  Song page tables (pool and arrangement rows, including repeated pattern
  lookups and a use-count scan per frame). The same analysis and duration
  calculations are recomputed for repeated API reads of an unchanged song.
- **Generator and preset validation rules live in more than one place.** The
  operations layer restates the generator range rules, timing rules, and preset
  rules that the model already enforces, and two operations each carry their
  own library-reference check loop. Changing one range or message can drift
  from the others.
- **The generator form mirrors its generator fields across conversions.** The
  form keeps a hand-written copy of every generator field and rebuilds the
  song generator, pattern parameters, and preset fields field by field. Adding
  or changing a generator field risks silently losing it in one conversion.
- **Applying a batch of operations copies the document several times.** A batch
  clones the pre-batch song as a baseline, clones it again for the isolated
  transaction app, deep-clones the built-in library, and manually initializes
  every app field. The duplicated initialization is another place to forget a
  new app field.

The KISS and optimization analysis also flagged a library id index, a
cross-frame strip geometry cache, and deeper audio library sharing. Those are
deliberately not part of this work (see Out of Scope).

## Solution

Four behaviour-preserving changes, except that generator and preset validation
errors at the operation/API boundary adopt the model's existing wording:

1. **Revision-keyed derived song cache.** The open song owns a monotonic
   document revision, bumped whenever the song document actually changes. One
   app-owned cache remembers, per revision, the derived pieces: the play-range
   duration outcome, the loop-seam finding, the full song analysis, and the
   Song page's pool/arrangement rows with pattern index and use-count maps. GUI
   surfaces (status-line duration, Song page rows/header/markers, warnings
   popup) and API read operations (`get_song_duration`, `analyze_song`) all
   read from that cache. The pure calculation rules stay single-source. The
   loop-seam finding is split into its own compile-free calculation: the Song
   page header reads it without forcing full analysis, and `analyze_song`
   reports the same calculation as part of its existing full-analysis result.
   Within the derived-fact surfaces (status-line duration, Song page
   rows/header/markers, `get_song_duration`, `analyze_song`), at most one
   full-song compile happens per document revision, no matter how many frames
   or read requests follow; any such compile during a Song page frame is the
   single shared duration measurement the status line requests. Other compile
   users (export summary, playback start, export write, audition preview, and
   tracker single-pattern projection) keep their existing behavior and are
   outside this budget.
2. **Shared generator and preset validation.** Generator, stored-block,
   generator-update, and preset operations call the model's existing range,
   timing, layout, and bars checks and map failures to the existing
   `validation_failed` operation error. Reference checks keep each operation's
   existing consulted-id set but share one explicit-list helper built on the
   model's missing-reference error; full model generator-reference validation
   is not applied where it would widen what an operation rejects. Error text
   adopts the model wording directly; acceptance and rejection rules, error
   code, and validation ordering stay unchanged.
3. **Canonical generator form.** The generator overlay form embeds one
   canonical song-generator block for all generator fields plus only the
   overlay-specific pattern chord, pattern-entry index, and keep-notes flag.
   Its generator output is a copy of that block, its pattern parameters derive
   from the block with the pattern chord substituted, and one shared
   preset-carried field mapping serves both the generator overlay (applied onto
   existing values, preserving non-preset fields) and the Library Presets
   editor (constructing its cycling values from the preset without inventing
   unrelated fields).
4. **Leaner batch transaction.** The batch operation keeps its isolated
   transaction model but centralizes transaction app construction in one
   host-owned constructor, removes the redundant pre-batch baseline clone by
   comparing against the still-untouched live song, and shares the built-in
   library instead of deep-cloning it. The transaction keeps one isolated song
   copy; atomic rollback, one undo snapshot, one dirty mark, follow-up order,
   latest-warning replay, changed-batch transport stop, and selection repair
   are preserved.

## User Stories

1. As a GUI user, I want the status-line estimated duration to be correct after
   every song edit, so that I can trust the transport figure.

2. As a GUI user, I want animation redraws (playback position, transient status,
   chat activity) to reuse the same duration and analysis results instead of
   recomputing them every frame, so that the app stays responsive.

3. As a GUI user, I want the Song page pool and arrangement tables to show
   current names, provenance, use counts, and layout labels after any edit, so
   that the page never displays a stale table.

4. As a GUI user, I want the Song header's loop-seam notice and the warnings
   popup to agree with the shared song analysis, so that warnings never
   contradict each other.

5. As a GUI user, I want the Song header's loop-seam notice to be computed
   without forcing a full song analysis, so that the Song page adds no extra
   compile beyond the one duration measurement the status line needs.

6. As a GUI user, I want the warnings markers on Song page pool rows to update
   immediately after tracker, generator, regeneration, or arrangement edits, so
   that warning feedback stays live.

7. As a GUI user, I want the duration and warnings to refresh after undo and
   redo, so that restoring a previous document shows that document's facts.

8. As a GUI user, I want opening, replacing, or creating a song, or applying a
   library template, to refresh all derived facts, so that no previous song's
   duration, warnings, seam, or rows carry over.

9. As a GUI user, I want changing the play range or looping setting to refresh
   the duration, play-range figures, and loop seam, so that transport edits
   take effect immediately.

10. As a GUI user, I want an invalid or unmeasurable play range to omit the
    duration figure and not recompile the song on every frame, so that an
    unmeasurable song neither shows a fabricated figure nor wastes work.

11. As a GUI user, I want pattern additions, deletions, renames, arrangement
    edits, library edits, and generator changes to refresh the Song rows and
    analyses, so that no edit path leaves stale output.

12. As a GUI user, I want cursor movement, scrolling, tab switches, overlay
    changes, status messages, and playback cursor movement not to invalidate
    song-derived data, so that transient UI state never causes needless
    recomputation.

13. As a GUI user, I want cached results to be identical to freshly computed
    results, so that the cache is invisible except for speed.

14. As an API caller, I want `get_song_duration` and `analyze_song` to share the
    same duration facts for the same document revision, so that the two reads
    cannot disagree.

15. As an API caller, I want `analyze_song`'s loop-seam finding to use the same
    compile-free seam rule the GUI shows, so that GUI and API seam warnings
    match.

16. As an API caller, I want repeated read operations on an unchanged document
    to reuse the cached analysis and duration, so that polling does not
    recompile the song.

17. As an API caller, I want reads after API document mutations, batches, undo,
    redo, file operations, or applying a library template to reflect the new
    document, so that no stale revision is ever returned.

18. As an API caller, I want the duration read's success result, `null`/failure
    behavior, and error semantics preserved, so that scripts continue to work.

19. As an API caller, I want the structure and values of the song-analysis
    result preserved, so that existing clients need no change.

20. As an API caller, I want invalid generator parameters and preset updates to
    still fail with `validation_failed` before confirm rules or mutations, so
    that rejected requests never change the song.

21. As an API caller, I want validation messages for generator and preset
    operations to use the consistent model wording, so that one rule has one
    message everywhere.

22. As an API caller, I want every accepted generator or preset value to remain
    accepted, and every rejected value to remain rejected, so that reuse does
    not change the contract.

23. As a maintainer, I want one document revision and one invalidation contract
    for all derived song caches, so that no surface has a private stale-data
    path.

24. As a maintainer, I want over-bumping the revision to be safe and a missed
    bump to be the only class of invalidation bug, so that edits are easy to
    reason about.

25. As a maintainer, I want the cache to be memory-only and absent from the
    stored song format, so that songs stay version 1 and no cache state is
    persisted.

26. As a maintainer, I want the pure duration, loop-seam, analysis, and row
    calculations to remain the single source of truth, with the cache only
    wrapping them, so that GUI and API cannot fork analysis rules.

27. As a maintainer, I want Song pool and arrangement rows derived once per
    revision with pattern index and use-count maps, so that per-frame scans over
    pool and arrangement sizes disappear.

28. As a maintainer, I want generator range, timing, layout, and bars rules
    defined once and reused where operations already enforce them, with each
    operation keeping its existing reference-check scope through one shared
    explicit-list helper, so that limits and messages cannot drift and no
    operation starts rejecting ids it previously accepted.

29. As a maintainer, I want one library-reference validation helper shared by
    generator validation and preset updates, so that each operation's checked-id
    set is explicit and no loop is duplicated.

30. As a maintainer, I want the generator overlay form to hold one canonical
    generator block plus only overlay-specific fields, so that adding a
    generator field cannot silently drop out of one conversion.

31. As a maintainer, I want one preset-carried field mapping shared by the
    generator overlay and the Library Presets editor, so that the preset's
    fields are read and updated through the same mapping on both surfaces.

32. As a GUI user, I want opening the generator form, typing, cycling, applying
    a preset, and generating to behave exactly as before, so that the form
    cleanup is invisible.

33. As a GUI user, I want a manual generator or pattern field edit (other than
    keep-notes) to clear the preset shortcut, pattern-chord cycling to clamp the
    pattern-entry index, song-chord cycling to leave it unchanged, preset
    application to reset it to zero, typed values to clamp, and keep-notes to
    default on, so that all existing overlay semantics remain.

34. As an API caller, I want a batch that fails at any entry to discard the
    transaction and leave the live song untouched, so that apply-ops stays
    atomic.

35. As an API caller, I want a changed batch to push exactly one undo snapshot,
    set one dirty mark, stop any running Song/Tracker transport, replay
    follow-ups in entry order, replay the latest warning in entry order, and
    repair stale selections as before, so that batch-visible semantics are
    unchanged.

36. As an API caller, I want an unchanged batch to take no snapshot while still
    replaying latest-generation warnings as before, so that no-op batches keep
    their current behavior.

37. As a maintainer, I want transaction app construction in one host-owned
    constructor, the baseline clone removed, and the built-in library shared
    rather than deep-cloned, so that a batch copies the song once and large
    built-ins read cheaply.

38. As a maintainer, I want every new app field to have only one transaction
    construction site to update, so that batch isolation stays correct as the
    app grows.

39. As a developer, I want tests that mutate the open song directly in test
    fixtures to use the same revision bump as production edits, so that tests
    prove the real invalidation contract rather than a test-only bypass.

## Implementation Decisions

### Document revision and cache contract

- The live app/document state owns one monotonic document revision counter. The
  song format and stored fields are unchanged (ADR 0001); the revision is
  runtime process state only.
- The revision bumps on every committed change to the open song: all song,
  pattern, arrangement, metadata, generator, library, play-range, and looping
  mutations; file open/replace; creating a new song; applying a library template
  to the open song; undo and redo restores; batch commit; and API document
  mutations. It routes through the app's existing mutation/edit choke points,
  with explicit bumps for paths that replace or restore the song rather than
  marking an edit (file open/replace, new song, undo/redo) and for the batch
  commit; applying a library template swaps the library and marks the edit
  through the existing edit hook.
- Failed validation, refused operations, dry-run/preview reads, no-op undo/redo
  stacks, and non-mutating reads do not bump. Over-bumping on a harmless
  non-change is acceptable; missing a bump that leaves stale data is a defect.
- Runtime presentation state never bumps the revision: transport position,
  status messages, cursor/selection, scrolling, active tab/screen/overlay, chat
  state, and playback start/stop when the song's stored playback settings do not
  change.
- One app-owned derived cache stores entries keyed by the revision they were
  computed for. It uses interior mutability so existing shared-reference read
  and status boundaries (the duration read, the analysis read, and the
  transport status/duration formatting) keep their signatures; internal
  analysis and row helpers may take the app/document or cache as needed. Cache
  borrows are short and never held across a mutation.
- The cache has lazily populated parts: duration outcome (facts or the failure
  reason), loop seam, full song analysis, Song pool rows, Song arrangement rows,
  and pattern-id index/use-count maps. A part computes only when a consumer asks
  for it. The cached duration outcome remembers failures as well as successes,
  so an unmeasurable song is not recompiled every frame and error text remains
  what the API reports.
- The cache is never serialized, persisted, exported, or copied into the stored
  song. It is cleared or superseded naturally when the revision changes or the
  song closes. A batch transaction app has its own cache; committing the batch
  installs the song and bumps the live revision.
- Existing pure calculations remain the source of truth: play-range duration
  measurement, loop-seam detection, full song analysis, and row derivation.
  The cache wraps them; it does not restate any timing, warning, seam, provenance,
  use-count, or label rule.
- The full analysis consumes one duration measurement from the shared duration
  part rather than measuring separately. The loop seam is extracted as a pure
  compile-free calculation depending only on looping, the valid play range, and
  the boundary patterns' first/last chord spans; the GUI header reads it
  without forcing full analysis, and `analyze_song` includes it inside its
  existing full-analysis result.
- Song pool and arrangement rows are derived once per revision, including the
  pattern-id lookup index, arrangement destination lookup, and use counts; draw
  and key-handling paths read the cached rows instead of rebuilding and
  rescanning.
- Compile budget contract (derived-fact surfaces only): at most one full-song
  compile per document revision across any number of frame draws, status
  renders, and read operations for the status-line duration, Song page
  header/markers/rows/warnings, `get_song_duration`, and `analyze_song`. The
  Song header, markers, warnings, and table rows add no compile of their own;
  any compile during a Song page frame is the single shared duration measurement
  requested by the status line. A song without a valid play range produces no
  compile. The separate compile users — the Export page's edit-keyed
  arrangement summary, playback start, export writing, library audition
  preview, and tracker single-pattern playback projection — are outside this
  budget and keep their current behavior.

### Generator and preset validation reuse

- Generator block validation in the operations layer builds the model's
  generator range description and calls `check_generator_ranges` for speed,
  meter, step, quantize, final bars, lowest note, density, transpose, and
  layout. The existing operation-layer bars check used only by generator update
  is replaced by a model bars-range helper extracted from song validation's
  existing `1..=256` check, so bars validation is shared where operations
  already validate it; generation operations keep validating bars inside the
  generator after their existing confirm gate, preserving request-error
  precedence. Separate timing validation calls the model's speed, meter, and
  step-denominator checks.
- Partial preset updates call the individual model range checks for the fields
  present in the update (speed, quantize, lowest note, density, layout); partial
  generator updates validate their merged block with the same full-generator
  range and bars checks after preserving the existing first-pass named-id check
  order.
- Reference checks keep each operation's existing consulted-id set and ordering:
  full generator-block validation retains its preset-existence-only reference
  check (generation operations do not newly reject missing chord, bass, drums,
  or tone ids); generator updates retain the ids present in the request (chord,
  bass, drums, melo_tone, sub_tone) plus the merged block's preset-existence
  check; preset updates retain the fields present in the request (chord, bass,
  drums, melo_tone, sub_tone). One shared
  explicit-list reference helper built on the model's missing-reference error
  serves these callers; each caller supplies its context and explicit ids. The
  model's full generator-reference check is not applied to generation
  operations where it would widen rejection sets.
- Model `ValidationError` wording is adopted directly at the operation/API
  boundary, with contexts matching the validated surface: `generator` for
  generator block and update validation, the model's preset context (for
  example `preset 3`) for preset updates, and the existing `origin.params` and
  `overrides` contexts where regeneration already delegates to model checks.
  Errors map to the existing `validation_failed` code. The operation layer no
  longer carries duplicate range constants or message text for the reused
  rules.
- Error code, validation-before-confirm ordering, mutation ordering, stored
  block versus explicit block behavior, and the set of accepted/rejected values
  are unchanged. Tests and documentation that quote the old operation-layer
  messages are updated to the model wording.

### Canonical generator form and shared preset conversion

- The generator form embeds the canonical song-generator block for all generator
  fields, plus only the overlay-specific pattern chord, pattern-entry index, and
  keep-notes flag.
- Converting the form to a song generator copies the embedded block. Converting
  to pattern parameters derives from the embedded generator block, substituting
  the pattern chord for the song chord. Timing derives from the embedded block.
- One shared mapping for the preset-carried generator fields (speed, chord,
  bass, bass quantize, drums, melody and sub tones, lowest note, density, use16
  flag, layout) is used by both surfaces. The Library Presets editor builds the
  form's non-preset block from the open song's generator (falling back to the
  built-in default generator when no song is open), applies the preset's
  carried fields through the same mapping, and reads back only preset-carried
  fields when cycling — removing the hand-written synthetic generator with
  invented defaults; the generator overlay applies the same preset-carried
  mapping onto its existing form, updating the preset id, song chord, and
  pattern chord and resetting the pattern-entry index while preserving every
  non-preset field (seed, bars, shared-identical, meter, step, final bars,
  transpose, and keep-notes).
- Preserved semantics: opening the form sets keep-notes true; toggling
  keep-notes does not clear the preset shortcut, while every other manual
  generator or pattern field edit does; applying a preset sets the preset id and
  pattern chord and resets the pattern-entry index to zero; cycling the pattern
  chord clamps the pattern-entry index to the new entry count without resetting
  it; cycling the song chord leaves the pattern-entry index unchanged; cycling
  the pattern-entry index wraps across the current chord's entries; typed
  numeric rows clamp to their maxima; other cycling, row navigation, and
  generation behavior stays as pinned today.

### Batch transaction cleanup

- The transaction continues to be a full app copy that executes operations
  through the shared operation dispatch against an isolated song and an inert
  audio stub that only mirrors live transport playing/position for operation
  guards.
- Transaction app construction moves into a single host-owned constructor over
  the live app and the transaction song. Fields that operations may read
  (workspace directory, filename, playback position mirror, live input octave,
  and generator-form snapshot used by preset creation) stay mirrored; view,
  history, API server, chat runner, and transport state stay inert.
- The pre-batch baseline clone is deleted. Before commit, the transaction's song
  is compared with the still-untouched live song. A changed batch pushes one
  snapshot of the live song, installs the transaction song, marks the edit, and
  replays follow-ups; an unchanged batch takes no snapshot.
- The built-in library is shared by reference-counted handle instead of
  deep-cloned, so constructing a transaction copies only the live song plus
  small scalars/strings.
- Preserved invariants: any entry error discards the transaction untouched;
  exactly one undo snapshot and one dirty mark for a changed batch; successful
  commit syncs audio library/looping, replays per-output follow-ups in entry
  order, stops any running Song/Tracker transport for a changed batch regardless
  of which entry changed the document, clears markers, refreshes tracker lanes,
  repairs stale pool/arrangement selections, and resets Song cursors/scrolls for
  generation; latest-generation warnings replay in entry order on both changed
  and unchanged batches.
- A narrow operation context replacing the full app in operation signatures is
  explicitly not introduced.

### Documentation and contracts

- Operation catalogs, API/CLI response shapes, and operation names stay
  unchanged. Only validation error wording may differ where model checks are
  reused; any docs or API/CLI examples quoting the old wording are updated.
- No new persisted fields, operations, or CLI flags are introduced.

## Testing Decisions

- Good tests assert observable behavior through the highest existing seam and
  never assert cache internals, internal representation, or "was cached" flags.
  Tests are deterministic, use temp directories and recording audio, and
  isolate setup through real app construction/operations.
- **Operation seam (existing):** tests invoke the shared operation dispatch with
  real `App` instances, following the existing duration-read, song-analysis,
  generator-validation, library-preset, generator-update, and batch test
  families. These cover validation wording/acceptance parity, API read sharing
  and refresh, and batch invariants.
- **GUI frame/input seam (existing):** tests drive frame drawing through the
  test support draw helper and input through key/mouse handlers, following the
  existing status-duration, Song warnings/lifecycle, Song rows/loop, generator
  overlay, and Library Presets tests. These cover repeated-frame compile reuse,
  status duration and Song header/rows/warnings refresh, seam rendering, preset
  application, and form behavior.
- **HTTP API seam (existing guardrail):** the existing wire tests for
  `analyze_song` and `get_song_duration` stay green; no new HTTP-only test seam
  is planned unless a wire-specific regeneration/refresh gap appears.
- **New test-only compile counter seam:** a thread-local counter at the
  full-song compile entry point, reset and read through test support; the
  single-pattern tracker compile is not counted. Only tests use it; it is
  compiled out of production builds. Assertions are scoped to derived-fact
  consumers, and tests avoid or reset around export summary, playback start,
  export write, audition preview, and tracker pattern compilation. Repeated
  draws, status renders, and API reads at one revision add at most one compile;
  a real edit, play-range/looping change, undo/redo, open/replace/new song,
  applying a library template, or batch commit causes exactly one compile on the
  next read that needs duration when the resulting song has a valid compilable
  play range, and zero when the play range is invalid (measure fails before
  compiling); a compile failure (for example a missing arrangement pattern)
  caches the failure outcome so repeated frames and API reads add no further
  compiles and GUI/API report the same omission/error; a Song page frame with a
  seam warning still totals at most one compile, proving the seam adds none.
- Cache correctness tests compare cached results against freshly computed
  results at each revision (duration facts, loop seam, full analysis, pool rows,
  arrangement rows) rather than inspecting the cache. Each invalidation trigger
  has a refresh test through its normal path; runtime-only state changes are
  tested to not add compiles.
- **Fixture contract:** tests that mutate the open song directly after any
  cached read must bump the revision through the same edit hook production uses
  or perform a real operation. Updating such fixtures is part of the work; no
  test-only cache bypass is added to production code.
- Validation tests keep/update existing rejection cases for every generator
  range, timing field, bars, layout, preset range, and missing library reference,
  pinning each operation's existing reference-check scope (no newly rejected
  ids), existing failure precedence (for example generation's invalid-bars
  rejection after the confirm gate), and validation-before-confirm ordering; the
  previously pinned speed-message substring test is updated to the model
  wording. Assertions use the operation seam and check `validation_failed`,
  unchanged song state, no undo snapshot, and validation-before-confirm
  ordering. Python CLI tests and docs examples are updated if they quote
  changed wording.
- Generator form tests exercise open/edit/cycle/preset apply/generate through the
  GUI seam and direct form checks where existing tests already use the form
  helper, covering preset clearing on manual edits except keep-notes, pattern
  chord cycling clamping the entry index, song chord cycling leaving it
  unchanged, preset application resetting it to zero, keep-notes default, and
  parity of preset field application between the overlay and Library Presets
  editor.
- Batch tests rely on the existing rollback, single-snapshot, dirty-mark,
  follow-up order, latest-warning, and sync suites as acceptance. Any additional
  test asserts observable batch behavior (e.g., a transaction reading the live
  built-in library and a failing batch leaving the live song untouched), not
  copy counts or sharing internals.

## Out of Scope

- **Library id index (O7).** Keep linear library lookups; do not encapsulate
  public library vectors behind accessors or maintain a stale-prone id index.
- **Cross-frame strip geometry cache (O11).** Keep the already-shipped
  per-frame local allocation/hit-test reductions; no composite-keyed geometry
  cache across frames.
- **Deeper audio library sharing (O13).** No reference-counted/copy-on-write
  sharing of the open song's library into audio. The audio preview continues to
  clone only the audition families it resolves (tones and instruments), pinned
  by its test; any future audio feature needing another family must extend that
  audition view.
- **Narrow operation context.** No `OperationContext`/`DocumentState`
  replacement for `&mut App` across operation signatures.
- **Persistence and format changes.** No cache fields in the song format, no v2
  format, no persisted override/recipe state (ADR 0001 stays binding).
- **New APIs and behavior rules.** No new operations, response shape changes,
  CLI flags, validation acceptance/rejection changes, or confirm-rule changes.
- **Already-shipped optimization work.** Tracker resolve/cell reductions,
  single-pattern compile, bar-dedup fingerprinting, arrangement validation set
  reuse, library/songs visible-window rendering, undo ring buffer, release
  profile, and earlier KISS dedupes stay as they are.

## Further Notes

- This spec covers the remaining deferred/spec-worthy items from
  `kiss-optimization-info.md`; its evidence (commit history and measurements)
  remains background, not requirements.
- Domain vocabulary: document revision, open song, derived cache, play range,
  loop seam, Song page, pool, arrangement, pattern origins, generator block,
  preset, batch transaction, audition library.
- Primary risk is invalidation coverage: any mutation path that changes the song
  without bumping the revision produces stale duration, warnings, seam, or rows.
  The implementation should enumerate and test every bump trigger, and the
  fixture audit must remove direct-mutation escapes in tests.
- Secondary risk is the batch transaction constructor: omitting a field that
  operations read changes batch results or isolation. Existing batch tests are
  the guardrail, and the single constructor is the place to update when app
  fields are added.
