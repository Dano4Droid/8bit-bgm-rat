# Handoff — 8bit-bgm-rat

Date: 2026-12-13
Repo: `C:\development\github\games\8bit-bgm-rat`

## Status

- `main` and `origin/main` are level at `db49325` ("Switch to the Song tab after
  opening a song from Songs"). The prior feature commits through `d698b0c`
  (compressed documents, audition-during-playback, pattern rename, arrangement
  replace) are intact.
- Working tree: the only tracked change is this `HANDOFF.md` rewrite. Untracked:
  `.scratch/pattern-chord-spans/` (new spec) and `.scratch/8bit-bgm-rat/tmp/` (scratch
  batches/logs, never commit).
- No code or tests were changed in this session; only code reading, design, and the
  new spec. The last recorded gate was green at `d698b0c`: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test` (397 lib + 2 e2e, one
  audio test ignored). That result is historical; do not claim it for `db49325`
  without re-running.
- No tickets exist yet for the new feature. The next session starts at ticket
  breakdown and implementation.

## Work done in this session

1. Answered domain questions about tones, instruments, chord progressions, pattern
   spans, regeneration and one-pattern operations (no artifacts beyond this summary).
   Relevant conclusions are now encoded in the new spec and the notes below.
2. Grilled the chord-span authoring design to closure: option A (tracker editor) was
   chosen; all decisions (surface, chord source, keys, invariants, undo, status,
   visibility, edge cases, docs) were settled and then synthesized into the spec.
3. Created and published:
   - `.scratch/pattern-chord-spans/spec.md` — `Status: ready-for-agent`, 40 user
     stories, 2 test seams. This is the authoritative design for the next work.
4. Option B (bar-aware `Generate pattern`) was discussed and deliberately scoped out;
   the editor exists so mid-bar spans can be authored without changing generation.

## Next steps

1. Split `.scratch/pattern-chord-spans/spec.md` into one-file-per-ticket tickets at
   `.scratch/pattern-chord-spans/issues/NN-<slug>.md`, following
   `docs/agents/issue-tracker.md`: `Status:` and `Blocked by:` near the top, acceptance
   boxes tied to the spec's stories and two seams. A suggested split:
   - `01` editor shell: open/close, playback gate, span list + navigation, session undo
     and status plumbing, view-only behavior.
   - `02` source and writes: progression/entry picker, defaults, repeat/base
     resolution, add/replace/sort, first-span bootstrap, delete rules.
   - `03` visibility: header location list with truncation, pool `spans` column; Info
     unchanged. Independent of `01`.
   - `04` integration tests and docs: all shell scenarios, regenerate/rebuild
     preservation, save/reload/copy, regressions, README tracker section.
   Dependencies: `02` blocked by `01`; `04` blocked by `02`, `03`.
2. Implement one ticket at a time per `AGENTS.md`: spawn one executor with the ticket
   path, the spec path and `skill://implement`; wait; verify every acceptance box plus
   the gate yourself; then review. Executors commit their own files and run
   `skill://code-review` on everything they changed.
3. Re-run the full gate after the last ticket and update the handoff/state docs only if
   the repo convention asks for it.

## Feature summary (read the spec for detail)

- Add a `Ctrl+K` chord-span editor to the tracker overlay. It lists a pattern's
  `chord_spans` and writes them from a library progression + entry picker.
- Spans remain authoritative for `Regenerate` (`Ctrl+R`/`Ctrl+Shift+R`) and `Rebuild`
  (`Ctrl+B`). Editing spans is non-destructive: current steps, playback and export are
  untouched, and regeneration must not re-resolve the library progression.
- Invariants: empty spans are valid (hand-made); when non-empty, step 0 exists and
  locations are ascending, unique, 0–15. Deleting the sole span returns to empty;
  deleting step 0 while other spans exist is refused.
- Empty spans + write above step 0 bootstraps only step 0 first (second write adds the
  mid-bar span). One undo snapshot per popup session, on first mutation.
- Visibility: tracker header `chord d +[8,12]` (first three extra locations then `…`);
  pool table gains a `spans` column (`-`, `1`, count). Pattern Info is unchanged.
- No model/schema change, no `origin` change, no hand-edited provenance flag. Missing
  library progressions leave the popup usable for view/delete with `Ins` disabled.
- Tests use only the existing app-shell tracker key seam plus direct `pool_rows`.
  `Ctrl+K` is unused in production.

## Domain facts from this session

- `ChordSpan { loc, notes, base }`: bar-relative loc (0–15), 12-cell role mask
  (`0` unused, `1` required, `2` root, `3` tone, `9` extension), optional explicit
  base. Spans are snapshots; `PatternOrigin` stores `params.chord` (progression id) but
  not the source bar/entry, so the editor cannot infer a chord and must ask.
- `Generate song` tiles a progression's entries across the arrangement and can split
  one bar at a mid-bar entry. `Generate pattern` uses one entry and always emits one
  span at 0; that is why option B was considered. `Regenerate`/`Rebuild` preserve
  stored spans.
- Validation already enforces first loc 0, ascending unique locs, loc < 16, non-empty
  masks with required/tone, and base fitting the mask. Reuse it; do not add a second
  rule.
- Built-in progressions 0, 2, 4, 5 and 6 start chords mid-bar; default progressions are
  8 bars with 4–11 entries (entries are chord-change points, not bars).
- Tone/instrument background: instruments are drum voices keyed 1–F (defaults BD/SD/HH
  noise, LT/MT/HT triangle) and override wave/sweep/decay/sustain/velocity; tones supply
  attack/release/vibrato. Regeneration defaults if a library id is missing: tone 7 bass,
  tone 15 drums, tone 0 everything else. Not needed by the new feature, but answers the
  design questions raised.
- Instrument preview sweeps one pitch per compiled sound tick (120 ticks/s), not per
  tracker row; rows last `speed * 48 / step` units.

## Environment / build (carry forward)

- Windows 10, MSVC, VS 2019 BuildTools. Build from a `vcvars64` shell.
- Known-good gate batch: write a `.bat` that calls
  `C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat`,
  then `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  Scratch batches belong under `.scratch/8bit-bgm-rat/tmp/`.
- **Never `cargo clean` or delete `target/`.** `pyxel-core` extracts SDL2 2.32.10 into
  its `OUT_DIR`; the current tree holds a verified extraction and re-extraction can hit
  an Android symlink failure without Developer Mode.
- Release builds need the debug tree's
  `target/debug/build/pyxel-core-<hash>/out/SDL2-2.32.10` copied into the matching
  `target/release/.../out/` before the first release build.
- `pyxel-core` is pinned to v3.0.6; compiled sound speed is 1 and plays at 120 ticks per
  second. `audio::init()` may only run once per process; the real-init test is ignored.
  No MIDI.
- `src/main.rs` stays at or under 100 lines (wiring only). See `AGENTS.md` and global
  rules for module/file ceilings.

## Authoritative artifacts

- `.scratch/pattern-chord-spans/spec.md` — this feature's spec and decisions.
- `.scratch/8bit-bgm-rat/spec.md` — the app's single design source (file model,
  compiler/generator/playback contracts, all pages, 21 test seams).
- `.scratch/compressed-documents/spec.md`,
  `.scratch/pattern-rename/spec.md`,
  `.scratch/arrangement-replace-references/spec.md`,
  `.scratch/audition-during-playback/spec.md` — shipped feature specs.
- `AGENTS.md` and `docs/agents/{issue-tracker,triage-labels,domain}.md` — workflow,
  ticket conventions, label vocabulary. `docs/agents/domain.md` expects
  `GLOSSARY.md`/`docs/adr/`, which do not exist in this repo; the feature spec notes
  this.
- `README.md` — user-facing behavior and keymap; this feature updates its tracker
  section only.
- Reference sources for generator/compiler behavior:
  `C:\development\github\8bit-bgm-generator\src\{generator,sounds}.py`,
  the pyxel-tracker editor, and `assets/defaults/`.

## Locked decisions / gotchas

- Patterns are 16-step definitions referenced by arrangement slots; editing a shared
  pattern affects every slot. Span edits are shared too, and the status must name the
  use count.
- Spans are stored per pattern and survive copy/save/load; regeneration and rebuild use
  them. Do not make regeneration depend on the library progression.
- `Ctrl+K` opens the editor only in the tracker. Dialogs, pattern Info, help and the
  generator overlay keep precedence; the tone editor and params popup also capture keys
  first.
- One undo snapshot per editor session, not per mutation. Refused/no-op opens push
  nothing. Mark the song dirty on mutation.
- Empty spans mean hand-made; do not seed them on open, and do not add a flag.
- Header keeps the first span's root and appends extra locations; pool column shows
  counts; Info stays read-only and detailed.
- Do not run checks between edits; run the gate after the last edit, and verify each
  ticket's named edge cases with targeted tests.
- Known pre-existing minor issue: `src/ui/app/tests/library.rs` is 417 lines, over the
  400-line test target but under the 600 ceiling. Leave it unless the ticket touches it.

## Suggested skills

- `to-tickets` — split the new spec into tracker tickets.
- `implement` / `implement-spec` — per-ticket execution from `.scratch/`.
- `tdd` — editor state, write/delete/bootstrap reducers, pool-row derivation.
- `codebase-design` — keeping the popup a clean sibling of the tone/params popups.
- `code-review` — after each executor's work, before accepting it.
- `diagnosing-bugs` — only if a pyxel/SDL/audio or build issue appears.
- `grilling` / `to-spec` — if the design reopens; otherwise the spec is settled.

## Handoff location note

The `handoff` skill defaults to `%TEMP%`. This file is in the repo because the user
explicitly asked to replace the previous `HANDOFF.md` in place. If a future handoff does
not need to persist in the repo, follow the skill and write it to the OS temp directory.
