# Handoff — 8bit-bgm-rat

Date: 2026-12-14
Repo: `C:\development\github\games\8bit-bgm-rat`

## Status

- The chord-span editor feature is **implemented and verified**. Tickets
  `.scratch/pattern-chord-spans/issues/{01-editor,02-visibility,03-integration-and-docs}.md`
  are done; their code, tests, README and app-spec changes are committed:
  `b6e62fb`, `9ce58a8`, `4c25186`, `990be6e`, `80302d4`, `1f49b68` (editor),
  `fa9641a` (visibility), `444648c` (integration and docs), plus this docs commit.
- Gate green at `444648c` (re-run, not historical): `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test` — 426 lib tests + 2 e2e,
  1 audio test ignored.
- `build-release.bat` ran successfully from a `vcvars64` shell; `target/release/bgmrat.exe`
  was rebuilt and copied to `C:\development\github\games\8bit-bgm-rat-exe\`.
- Working tree after the docs commit: clean except untracked
  `.scratch/8bit-bgm-rat/tmp/` (scratch batches/logs, never commit).

## Work done in this session

1. Spawned one executor per ticket (spec + ticket + `skill://implement`), verified each
   diff and ticket checkbox independently, and re-ran the full gate after every ticket.
   Each executor committed its own files and ran `skill://code-review` (Standards and
   Spec in parallel); all blockers/majors were fixed before acceptance.
2. Shipped `Ctrl+K` chord-span editor (`src/ui/tracker/spans.rs` + `spans/edit.rs`,
   `spans/draw.rs`), header `+[locs]` visibility, pool `spans` column with the dynamic
   width budget, and `Table::header_line` clipping.
3. Added `src/ui/app/tests/{tracker_spans,tracker_spans_focus,tracker_spans_ops,tracker_spans_visibility}.rs`;
   updated the README tracker section and the three authorized app-spec sentences.

## Deviations / known spec wording gaps

- Editor tests are split across `tracker_spans.rs` (461 lines) and
  `tracker_spans_focus.rs` (305) instead of one spec-named file: one file reached 702
  lines, over the 600 test ceiling. All spec branches are covered.
- Focus identity: after a write that inserts a span before the focused one, the stored
  focus index shifts so the same span stays focused ("focus does not move" in the spec
  would leave an out-of-range index). After deleting a span above the focused row, the
  focus index likewise shifts down. Pinned by tests; the feature spec's literal wording
  ("otherwise focus is unchanged") is stale and can be tightened if the spec is touched.
- Playback-gate status text is `cannot open spans while playing` (spec pins only that a
  status is set).
- `src/ui/tracker/mod.rs` is 301 lines (300 target, 400 ceiling) and `src/ui/song.rs`
  382; both are within the hard ceilings.

## Environment / build (carry forward)

- Windows 10, MSVC, VS 2019 BuildTools. Cargo and the release script need a `vcvars64`
  shell: `C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat`.
- Gate batch pattern: call `vcvars64`, then `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`. Scratch batches belong
  under `.scratch/8bit-bgm-rat/tmp/`.
- **Never `cargo clean` or delete `target/`.** `pyxel-core` extracts SDL2 2.32.10 into
  its `OUT_DIR`; the debug and release trees both hold verified extractions.
- `pyxel-core` pinned to v3.0.6; `audio::init()` may run once per process; the
  real-init test is ignored. No MIDI.
- `src/main.rs` stays at or under 100 lines (wiring only).

## Authoritative artifacts

- `.scratch/8bit-bgm-rat/spec.md` — the app's single design source (now includes the
  `spans` pool column, `+[locs]` header and `Ctrl+K` keymap).
- `.scratch/pattern-chord-spans/spec.md` — this feature's spec (ready-for-agent; all
  tickets complete).
- Shipped feature specs: `.scratch/compressed-documents/`, `pattern-rename/`,
  `arrangement-replace-references/`, `audition-during-playback/`.
- `AGENTS.md`, `docs/agents/{issue-tracker,triage-labels,domain}.md` — workflow.
- `README.md` — user-facing behavior; the tracker section documents the editor.
