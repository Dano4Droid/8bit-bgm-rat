# 13: Open-song document read operation

**What to build:** The missing document read family. Spec story 12 requires API reads to return the app's current state including the open song, and the Implementation Decisions require a "document reads" family, but tickets 02–07 delivered only `list_songs` (rows with counts) plus library/generator/playback/settings/template reads. An agent therefore cannot see pattern ids, steps, arrangement slots or chord spans before editing, and `assets/omp-skills/bgmrat-api/SKILL.md` already tells it to call a `get_song` read that does not exist.

Add a side-effect-free `get_song` read operation that returns the open song document as JSON (the model's own serialized form — the same data the compressed song file holds), plus the active filename binding and dirty flag, exposed through `POST /op/get_song`, listed in the generated operation reference, and described accurately in the external skill source.

**Blocked by:** None (all implementation tickets complete)

**Status:** resolved

- [x] `get_song` is a Read-classification operation returning the open song document (metadata, generator block, patterns with ids/names/layout/chord spans/steps, arrangement slot ids, playback/loop/play-range, libraries) plus `filename` (null when untitled) and `dirty`; no undo snapshot, no dirty change, no summary.
- [x] `POST /op/get_song` works through the shared envelope with read-only semantics; the operation is in the generated reference and the bidirectional reference/dispatch cross-check tests.
- [x] Operation-layer and real-TLS API tests prove the document matches live state (including after mutations), untitled songs return `filename: null`, and reads remain side-effect free and summary-free.
- [x] `assets/omp-skills/bgmrat-api/SKILL.md` no longer references phantom operations; its typical sequence names the real document/pattern/library reads.
- [x] Existing suite stays green; `cargo fmt` clean; zero new warnings.

## Findings

- Operation: `get_song` (`OperationRequest::GetSong`, `OperationClass::Read`, name in `request_meta.rs`). Output `AppOutput::SongDocument { filename: Option<String>, dirty: bool, document: Song }` nested under `OperationOutput::App` in `outputs_app.rs` (the flat output/results files were at the 400-line ceiling), executed side-effect free in `app_state_ops.rs::get_song` (clone live song via `open_song`, plus `app.filename`/`app.dirty`; no snapshot, no summary in `outputs_app.rs::summary`).
- Result shape (real TLS): `{"ok": true, "result": {"filename": "anthem" | null, "dirty": bool, "document": <Song serde/file form: format, version, libraries, metadata, generator, patterns, arrangement, playback>}}` — no `summary` key. Encoded in `results_app.rs` via `serde_json::to_value(document)`; parsed in `parse_app.rs`; specified in `reference_app.rs` (full generator block in the example after review).
- Reference/dispatch cross-checks updated to 76 operations (33 + 28 + 15 specs across `reference.rs`/`reference_library.rs`/`reference_app.rs`): name list, exact `operation_names()` order, and request-example parse list in `api/tests/reference.rs`; classification case `(GetSong, Read, "get_song")` in `operations/tests/app_family.rs`.
- Tests: operation-layer `get_song_returns_the_live_document_without_side_effects` (untitled `filename: None`, document == live song, no snapshot/dirty/summary; after `rename_pattern` the read shows "Lead" with dirty true and undo unchanged; after save `filename: Some("anthem")`, dirty false) and real-TLS `get_song_returns_the_live_document_over_the_wire` (same live-match before/after wire rename and `save_song_as`, `filename: null` untitled, no `summary` key, undo unchanged by reads). Help line-count assertion 442 -> 443 for the lengthened Chat operations entry.
- Docs: `SKILL.md` inspect bullet and typical sequence now name `get_song`, `get_library`, `get_song_generator`, `list_songs` (patterns live in the `get_song` document; phantom "pattern/library reads" wording removed); README reads enumeration and the Chat help operations entry mention the open-song document read.
- Verification: `cargo test` green — lib 858 passed / 0 failed / 2 ignored, end-to-end 2 passed; `cargo fmt --check` clean; `cargo check` 0 warnings.
- Code review (parallel sub-agents vs HEAD `917b125`): Standards PASS (0 blockers/majors; 3 minor judgement smells, test-destructure duplication fixed by extracting a `song_document` helper); Spec PASS with one P3 (truncated generator in the response example) fixed by expanding it to the full `SongGenerator` field set.
- Commit: `63c3d67ae7c753fd0c18e633cb9432805c81e9de` "Add get_song open-song document read (ticket 13)" (16 files). This ticket file stays uncommitted with the other pre-existing untracked `.scratch/omp-chat/` files.
