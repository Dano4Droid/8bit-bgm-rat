Status: resolved

# 01: `generate_song` generates from the stored generator block

**What to build:** After `update_generator` stores the intended block,
`generate_song {"confirm": true}` works with no `generator` field at all — the
operation uses the song's current stored generator block verbatim, exactly the
block `get_song_generator` reads and the same block the GUI overlay generates
from. Sending a full explicit `generator` block keeps working verbatim
(validated, generated from, and committed as the song's generator block on
success — today's behavior untouched). The read-and-resend round trip
(read block → strip nothing → heredoc resend) is no longer necessary.

The payload field `generator` becomes optional: absent or JSON `null` passes
parse and resolves at execution — the block is whatever the song holds when
the operation runs, which makes the `apply_ops` sequence "update_generator
entry → generate_song entry (no `generator` field)" generate from the block
the first entry just stored. Every song always has a generator block, so the
absent path never fails to resolve.

Validation order is unchanged and stays exactly as shipped: absent/explicit
resolution first, then generator validation, then the
confirm-over-non-empty-pool rule, then generation. A stored block that fails
validation is rejected `validation_failed` with the same message an explicit
block would give, changing nothing — no block commit, no pool replacement.
The result shape stays `{patterns, bars, warnings, summary}` in both modes;
`warnings` semantics unchanged; the confirm rule is enforced identically in
both modes.

Reference and skill updates land in this ticket: the `generate_song`
reference entry documents the optional field and the absent-means-stored
rule; the skill's generation guidance leads with the stored-block path
(`update_generator` → `generate_song` with no `generator` field), keeping the
explicit block as the documented alternative.

**Blocked by:** None (can start immediately).

- [x] `generate_song` with `generator` absent or `null` generates from the song's current stored block, with a result identical (same `patterns`, `bars`, `warnings`, `summary` shape) to sending that block explicitly
  - Evidence: `ui::operations::tests::generate_stored_block_tests::absent_generator_generates_from_the_stored_block_like_sending_it_explicitly` (absent vs explicit outputs equal, song equals the pure `generate_song` result, generator block byte-identical after); wire: `library_generator::generate_song_without_generator_uses_the_stored_block_over_the_wire` (absent and null, per-key equality with the explicit run).
- [x] The absent path validates the stored block through the same validation as an explicit block; an invalid stored block fails `validation_failed` before anything changes (no block commit, no pool replacement, no snapshot)
  - Evidence: `absent_generator_validates_the_stored_block_before_anything_changes` (same speed message, song unchanged, no snapshot); wire: `library_generator::generate_song_stored_block_validates_like_an_explicit_one_over_the_wire` (absent and explicit messages equal, song/undo/dirty unchanged).
- [x] A full explicit `generator` block behaves verbatim as today, including being committed as the song's generator block on success
  - Evidence: pre-existing tests kept passing un-re-pinned (`generate_song_matches_the_pure_generator_and_needs_confirm_over_a_pool`, `library_generator::generate_song_needs_confirm_over_the_pool_then_commits`, warnings and illegal-density wire tests) with only the `Some(...)` constructor wrap.
- [x] The confirm-over-non-empty-pool rule fires in both modes; validation order is generator validation, then confirm rule, then generation
  - Evidence: `generator_validation_precedes_the_confirm_rule_in_both_modes` (invalid block + missing confirm answers validation_failed in both modes; valid stored block over the pool answers confirmation_needed).
- [x] A fresh song with its default stored block generates without `generator`
  - Evidence: `a_fresh_song_generates_from_its_default_stored_block` (empty pool, no confirm flag, succeeds).
- [x] Inside `apply_ops`, an `update_generator` entry followed by a `generate_song` entry without `generator` generates from the entry-stored block; the same sequence with a later failing entry rolls back the whole batch cleanly
  - Evidence: `generate_stored_block_tests::a_batch_configures_then_generates_from_the_entry_stored_block` (patterns equal the pure result of the configured block, one snapshot); `a_failing_later_entry_rolls_the_configure_generate_batch_back` (song/undo/dirty exactly pre-batch); wire: `batch::configure_then_generate_uses_the_entry_stored_block_and_rolls_back_cleanly` (both halves, per-song equality assertions).
- [x] Result shape `{patterns, bars, warnings, summary}` unchanged in both modes
  - Evidence: `OperationOutput::SongGenerated` encoding untouched (`results_library.rs`); absent/explicit per-key equality in both the operation-seam and wire tests above; the full suite is green (1135 passed).
- [x] The `generate_song` operation-reference entry documents the optional `generator` field and the absent-means-stored rule; reference cross-check tests stay green
  - Evidence: `reference_library.rs` entry rewritten (examples still parse per `reference_examples_parse_to_their_operations`); new needle test `reference::reference_documents_generate_song_stored_block`; all 10 reference tests green.
- [x] The `bgmrat-api` skill's generation guidance leads with the stored-block path and keeps the explicit block documented as the alternative
  - Evidence: `assets/omp-skills/bgmrat-api/SKILL.md` "Partial generator updates" now opens with "Generate from what is stored" (update_generator then generate_song with no field, batch sequence, validation parity, explicit block as the alternative).

## Answer

Implemented in commits `3d25740`, `7233ce1`, `7135245`, `f0a29e1` and the
review-fix commit on `main`.

- **Code review:** both axes APPROVE — Standards 0 blockers / 0 majors
  (1 minor: mixed ticket-status vocabulary; sibling-feature tickets 02/03 are
  the other agent's files), Spec 0 blockers / 0 majors (1 minor: the
  reference `request_example` no longer demonstrates an explicit block; the
  description text still documents the explicit path). The addressable
  review findings were fixed: the wiring-only tautology test was deleted,
  `stored_block` renamed to `stored_mode`, and the now-626-line
  `library_generator.rs` test file was split by behavior family — the
  `generate_song` tests moved to `src/ui/api/tests/generate_song.rs`
  (9 tests, all green).

- **Core:** `OperationRequest::GenerateSong.generator` became
  `Option<SongGenerator>`; `generate_song_op` resolves `None` at execution to
  the open song's stored generator block (`open_song(app)?.generator.clone()`),
  validates it through the same `validate_params` path as an explicit block,
  applies the same confirm-over-non-empty-pool rule, then generates. The
  stored-block path skips the `song.generator = generator` write (nothing to
  commit; `apply_generated_song` still performs the single snapshot/pool/
  arrangement edit). Explicit blocks keep today's behavior verbatim, including
  the block commit on success.
- **Parse:** `parse_generator::generator()` returns `Option<SongGenerator>`;
  absent and JSON `null` pass; a present block that fails to deserialize
  rejects with the unchanged message `generator is invalid: {error}`.
- **Batch seam:** resolution-at-execution makes `update_generator` ->
  `generate_song` (no `generator`) generate from the entry-stored block; a
  later failing entry rolls the whole transaction back (batch isolation was
  already in place; tests at both the operation seam and the wire prove it).
- **Checks:** `cargo fmt --check` clean; full `cargo test` 1135 passed /
  0 failed / 3 ignored (baseline 1124 + 11 new); Python CLI suite 90 passed.
  No new clippy warnings (set identical to baseline).
- **Tests added:** 8 operation-seam tests
  (`src/ui/operations/tests/generate_stored_block_tests.rs`), 3 wire tests
  (`src/ui/api/tests/library_generator.rs`), 1 wire batch test
  (`src/ui/api/tests/batch.rs`), 1 reference needle test
  (`src/ui/api/tests/reference.rs`).
- **Deviations from ticket:** none. The only mechanical touch outside the
  listed files is the `Some(...)` wrap at the six existing `GenerateSong`
  construction sites (request-enum change requires it); UI overlay behavior
  is unchanged (`src/ui/generator/actions.rs` passes the form block
  explicitly, exactly as before).
