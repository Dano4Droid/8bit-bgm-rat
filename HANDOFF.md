# Handoff — 8bit-bgm-rat

## Status

- Repo: `C:\development\github\games\8bit-bgm-rat`.
- Git: all 11 app tickets implemented (`873df7d`), marked done (`ed491d0`), post-completion fixes through `5153cf6`, the compressed-file feature through `b5ba723`, the audition-during-playback feature and the Song-page interaction fixes (`ef386dc`…`5834359`), then pattern rename (`08b1915`, `6cdb736`, `29ae3d1`) and the arrangement replace split (`d698b0c`). `origin/main` is level with `main` at `d698b0c`. `AGENTS.md`, `docs/` and `.scratch/8bit-bgm-rat/tmp/` stay untracked.
- Implementation state: app tickets 01–11, compressed-file 01–03, audition-during-playback 01–03, pattern-rename 01–02 and arrangement-replace 01 all done and independently verified. Quality gate green: `397 passed, 0 failed, 1 ignored` (lib), `2 passed` (seam-17 `tests/end_to_end.rs`), no doc tests; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean. The one ignore is `audio::tests::pyxel_initializes_at_most_once_and_never_blocks_startup`, which needs a live audio device.
- Built: `Cargo.toml`/`Cargo.lock` (`flate2` added as a direct dependency at the version already resolved in the lock), `assets/defaults/` (the four source JSONs verbatim), `src/{model,storage,tracker,generator,audio,ui}`, `tests/fixtures/compile_{song,expected}.json` plus the Python regenerator, and `tests/end_to_end.rs` against the `src/lib.rs` target. Song/template files are gzip streams written and read in `storage::document`; `storage/container_tests.rs` holds the container failure tests. `src/main.rs` is 86 lines of wiring; app state and the event loop live in `src/ui/`.
- Design source is still single: `.scratch/8bit-bgm-rat/spec.md` (689 lines, 94 stories, 21 seams), updated 2026-12-13 for the gzip container. Audit history applied: the three 2026-12-10 parity audits, both 2026-12-11 gap passes, the editor-completeness pass, and the six 2026-12-12 design items. The compressed-file feature has its own spec at `.scratch/compressed-documents/spec.md`, pattern rename at `.scratch/pattern-rename/spec.md`, and arrangement insert-vs-replace at `.scratch/arrangement-replace-references/spec.md`. No open design questions.
- Tickets: `.scratch/8bit-bgm-rat/issues/01`–`11` (2026-12-12), and `.scratch/compressed-documents/issues/01`–`03` (2026-12-13).
- Verification workflow: each executor ran `skill://implement` → commit → `skill://code-review`; the main agent re-ran the gate and checked every acceptance box against the diff. Verification found and fixed: ticket 02 pushing `main.rs` past 100 lines, ticket 05 leaving a stale duplicate `bar_spans` with the invalid derived-base bug, ticket 06's silent backend ignoring `seek_tick` and its suite opening a real audio device, ticket 08's paste lane shift and whole-paste overflow, ticket 09's overlay `Ctrl+R`/`Ctrl+B` never reaching the action, ticket 10's stale action bar and post-mutation undo snapshots, ticket 11's empty-Song-page arithmetic panic plus the duplicate Drums page reducer, and the compressed-file ticket 01 test decoder living in the module index instead of the production decoder.

## Ticket set (published 2026-12-12)

11 tracer-bullet tickets, one file each under `.scratch/8bit-bgm-rat/issues/NN-<slug>.md`, each with `Status:`, `Blocked by:` and per-ticket acceptance boxes tied to the spec's test seams. **01–11 are `done` with every box ticked.**

```mermaid
flowchart TD
  T01[01 Scaffold] --> T02[02 Model & defaults]
  T02 --> T03[03 Storage]
  T02 --> T04[04 Compiler]
  T02 --> T05[05 Generator]
  T02 --> T06[06 Audio]
  T04 --> T06
  T03 --> T07[07 Shell & strip]
  T06 --> T07
  T07 --> T08[08 Song & tracker]
  T08 --> T09[09 Generator page]
  T08 --> T10[10 Library pages]
  T09 --> T11[11 Integration]
  T10 --> T11
```

- **01 scaffold-terminal-skeleton** — Cargo deps (no `midir`), terminal setup/restore, event loop skeleton, audio trait declaration; SDL2/MSVC build settled.
- **02 model-defaults** — song/library/template/settings structs, ids, layouts, lane step objects, validation, defaults conversion; four source JSONs embedded as built-in library (seams 8, 9).
- **03 storage** — song/template load/save, atomic writes, injectable settings path; corrupt/version/out-of-range fallbacks (seam 6, story 7).
- **04 compiler** — `sounds.py` port, range slicing, typed `CompileError::NoTone`; committed fixture parity (seams 7, 13 partial).
- **05 generator** — `generator.py` port: 1..256 bars, repeat-span sharing, `share_identical`, one-bar regeneration, `chord_spans`, `check_melody` (seams 10–12).
- **06 audio** — pyxel headless init, play/stop/position, step view, `slice_start_tick`/`seek_tick`, `audio unavailable` fallback (seams 5, 12, 13).
- **07 ui-shell-strip-pages** — shell layout ladder, piano strip geometry/hit-testing/input, `?` help overlay, Songs/Configs/Export tabs (template file actions; `Apply to song` wiring lives in 10), Save As + open/new dirty prompts, `src/ui/widgets/` created here, mouse-target registry, status-line transient messages; Song/Library placeholders (seams 1–4, stories 2, 8, 45, 51).
- **08 song-tracker** — transport/play range, tracker grid editing (tone/volume/gate/note), drums reducer, range ops (`slice_start_tick`/`seek_tick`), pattern copy/arrangement slot operations, tracker bindings for Rebuild/Regenerate/bar-start navigation, popups, dialog keys, labelled undo, dirty/save (seams 18, 20 partial).
- **09 generator-page** — generator overlay (opened from Song with `G`) keys, Generate song/pattern wiring, transpose/keep-notes commit, pattern editing updates every slot, pool deletion, Regenerate/Rebuild (seams 19, 38). Blocked by 05, 08 (05 supplies the generation algorithm the Generate boxes need).
- **10 library-pages** — all seven editors, form-row/name-editor rule, `P`/`Space` previews plus pattern previews (seam 21, Library Drum/Bass/Rhythm editors), list actions (`Add`/`Copy`/reorder/rename/Presets `Apply`), reference guards, template `Save from song`/`Apply to song` (seams 14–16, 21).
- **11 integration-manual-pass** — end-to-end load→generate→edit→save→export→reload, full quality gate, manual TUI pass from a temp cwd, `code-review` over the whole implementation (seam 17).

- Order was 08, then 09 and 10, then 11 — all done. 10 was gated on 08 rather than 07 because its reference guards and `Apply to song` need the open-song context the Song page provides.

## Compressed file format (2026-12-13)

Songs and templates are now one gzip stream (level 9, mtime 0, no name/comment, single member) of canonical pretty JSON plus a trailing newline, with the same names and extensions. Loading sniffs `1f 8b`; anything else takes the legacy plain-JSON path, so every pre-compression file still opens and the next save compresses it. The schema and its `format`/`version` fields are unchanged — compression is transport. A bad, truncated, trailing-bytes or over-64-MiB stream is refused as `LoadError::Decompress` with `cannot decompress <path>: <reason>` on the status line; a decoded payload that is not JSON or not a valid document keeps the existing parse/validation errors. Decoding stops at 64 MiB + 1 bytes rather than buffering an over-cap payload. Settings and `export/music.json` stay plain. Encoded bytes are not a determinism contract; tests compare decoded JSON.

- Spec: `.scratch/compressed-documents/spec.md` (2026-12-13; 34 stories, two seams — the storage document API and seam 17). The authoritative app spec's file model, loading, saving, story 6 and seam 8 were updated in `bed83ea`.
- Tickets, all `done`: **01 compressed-round-trip** (gzip write, magic sniff, legacy read, the three raw-byte tests and the two byte-stability tests updated), **02 refuse-bad-streams** (`LoadError::Decompress`, single member + trailing bytes, 64 MiB bounded decode, corrupt-open leaves document/dirty/undo untouched), **03 e2e-and-docs** (seam-17 magic/plain-export/reload assertions, design-spec alignment, manual pass).
- Commits: `bbf9d0a`, `686621c`, `d641b75`, `d38b372`, `bed83ea`, `b5ba723`.
- Manual pass (2026-12-13, real debug binary in a ConPTY from a temp cwd): `audio ready`; Ctrl+N → generate 12 bars ("Generated song") → shared pattern tracker edit → Ctrl+S → "Saved" → Export → "Exported" → relaunch/Enter → "Loaded". Saved `Song.bgmrat` was 4,673 B on disk from 129,250 B decoded (27.7:1); `export/music.json` stayed 32,027 B plain JSON with 4 channels × 5 fields.

## Pattern rename (2026-12-13)

- Spec: `.scratch/pattern-rename/spec.md` (25 stories, no new seams); tickets 01–02 both `done`.
- `F2` on the Song page opens a "Rename pattern" dialog for the selected pool pattern, whichever pane has focus. Printable ASCII including `*` (a `Pattern` charset on the shared `TextField`), 64-character typing cap, loaded names kept whole; empty names refused inline via the shared `enter a name` guard; duplicates allowed; one undo snapshot per applied rename; marks the song dirty; playback continues; transient `Renamed`.
- Two commits built the feature: `08b1915` (charset + shared dialog error clearing) and `6cdb736`/`29ae3d1` (dialog, `F2` arm, help, docs, ten shell tests).

## Arrangement insert vs replace (2026-12-13)

- Spec: `.scratch/arrangement-replace-references/spec.md`; ticket 01 `done` (`d698b0c`).
- `p` now replaces the reference in the slot at the arrangement cursor; `Shift+P` (and `Insert`) inserts. Replace is one `Vec<PatternId>` write: slot count, play range, cursor, focus and the definitions stay put, a same-id replace is a true no-op, an empty arrangement falls back to insert at slot 0, and the transport keeps running. The arrangement bar gained a `Replace` button. Tests live in `src/ui/app/tests/song_replace.rs`.

## Ticket audit (2026-12-12)

Two read-only reviewer agents audited the published set before any implementation: a coverage audit (all 94 stories, 21 seams, module layout, order, contingencies) and an accuracy audit (every number, dependency version, keymap, constant cross-checked against the spec and both source repos). Results: 21 seams + quality gate fully pinned, module layout and order complete, contingencies placed; every factual claim verified (counts 8/24/8/8/63/16/6, `BASE_HIGHEST_NOTE = 26`, progression 5 `chord_spans` loc 0/8, beat 36/tick 6, pyxel rev → `pyxel-core` v3.0.6, all crate versions).

Fixes applied by one agent and verified by a second (13/14 PASS; the one miss, the leftover tone-rename box in 08, was removed manually):
- 09 `Blocked by` corrected to 05, 08 (the only structural edge error).
- The two major coverage holes closed: `?` help overlay → 07; generator transpose/keep-notes → 09.
- Seam-21 pattern previews moved from 09 to 10 (Library-owned).
- Prose corrections: `effect` control → note (08), `start_tick` → `slice_start_tick`/`seek_tick` (08), forward `repeat` rejection out of tracker range ops (08), unspecifiable tone-rename-labels box removed (08), generator tab → overlay opened with `G` (09), "Regenerate accompaniment" → Regenerate `Ctrl+R`/`Ctrl+Shift+R` + Rebuild `Ctrl+B` (09), six → seven sub-pages (10), `Apply to song` ownership moved out of 07's Configs description.
- Minor ownership items named: pattern Copy/slot operations (08), library list actions + Presets Apply (10), template file actions (07), Save As + open/new dirty prompts (07), `ui/widgets/` created in 07, tracker Ctrl+B/Ctrl+R/Ctrl+↑↓ bindings (08), status-line transient messages (07), mouse-target registry convention (07).

## Closed design items (2026-12-12)

All six were resolved in `spec.md` using the recommendations below. The consistency re-scan and three review rounds also fixed: Generate pattern ignoring a zeroed `bars`; refusal wording limited to field ranges; timing changes covering full-width range paste/delete; Export listing the no-tones error; `Backspace` scoped to typed rows; the shell referencing the single name-editor rule; Chords `bars` naming `Enter`/`Esc`; and repeat-span equality constraining growth as well as shrink.

- **Generator overlay.** Enumerated rows cycle with `←`/`→`; booleans toggle with `←`/`→` and `Enter`; only `seed` and `bars` accept typed digits, `numstock`-accumulated and clamped; `Backspace` zeroes a typed row; the only field-range refusal is a zeroed `bars` on Generate song (Generate pattern ignores it).
- **Tone audition.** Every audition and re-audition uses the last strip-clicked note on the current screen, else `melo_lowest_note` (28 with no song), never the cursor lane's note.
- **Zero-tone library.** Load rejects an empty tone list; Save, Save As and Save from song refuse; the compiler returns typed `CompileError::NoTone` if bypassed; playback and export surface it; audition stays a silent no-op.
- **Library form rows.** A click focuses a form row; name rows use the shared append/`Backspace`/`Enter`/`Esc` editor stated once in the Library section; numeric rows are keyboard-edited with no caret.
- **Chords `bars`.** Inline edit clamped `1..=256`; a shrink is refused (never pruned) when it would cut a mask or repeat/source span or leave an entry at or after `bars * 16`; a growth is refused when it would make a trailing repeat's span outgrow its source.
- **Song defaults.** Creation initializes preset 0's speed, 4/4, 1/16; Generate song is thereafter the only writer; per-pattern timing is edited through tracker popups, range paste/delete, Regenerate or Clear; there is no song-settings editor.

## Authoritative artifacts

- `.scratch/8bit-bgm-rat/spec.md` — the only design source. Problem, solution, 94 user stories, every implementation decision (file model and schemas, patterns/channels/tempo, storage, generator, compiler, playback, export, UI shell, piano strip, all pages, keymap, module layout, implementation order), 21 test seams plus the quality gate, out of scope, contingencies.
- `C:\development\github\8bit-bgm-generator\src\generator.py` — generator algorithm; the Python control flow is the contract wherever the spec is silent.
- `C:\development\github\8bit-bgm-generator\src\sounds.py` — `compile` / `putNotes` contract for `music.json` (4×5 channel format).
- `C:\development\github\8bit-bgm-generator\src\generator.json`, `rhythm.json`, `tones.json`, `patterns.json` — built-in library source data; copied verbatim into `assets/defaults/` and embedded with `include_str!`.
- `C:\development\github\pyxel-tracker\editor.py` — tracker layout, `dict_playkey`, note entry, drum-key entry, tone editor, params popup, piano strip.
- `C:\Users\dana_\.cargo\git\checkouts\pyxel-6764657844044efe\66c3a9f\crates\pyxel-core\src\` — the pinned pyxel API (`init`, `channels`, `Sound::set`, `Channel::play`/`stop`/`play_position`) and the seek/loop clock semantics the playhead mirrors.
- `tests/fixtures/generate_compile_expected.py` — the only Python at fixture time; the Rust test never invokes it.

## Locked decisions

- Rust + `ratatui` + `crossterm`. Tabs `Songs`, `Configs`, `Song`, `Library`, `Export`.
- Tracker, generator, help and all dialogs are **content-area**; status line, tabs, piano strip and hints stay visible.
- Four file kinds in the cwd: `<name>.bgmrat` (self-contained: embeds its whole library), `<name>.bgmrat-config` (optional template, no reserved name), `.bgmrat-settings`, `export/music.json`. Songs and templates are gzip streams of canonical pretty JSON; plain JSON still loads; settings and the export stay plain. Built-in libraries are compiled in; no `default.bgmrat-config` on disk.
- **No MIDI.** No `midir`, no port, no MIDI state, no MIDI file export. Note entry is the computer keyboard; audition is mouse.
- Patterns are 16-step definitions; the arrangement stores id references; editing a pattern updates every referencing slot.
- A pattern has four channel lanes but a step stores five named lane objects (`melody`, `bass`, `sub`, `drums`, `reverb`), so data survives a layout change. Only active lanes play; the tracker shows active lanes first, then inactive ones dimmed.
- Generator is a Rust port of `generator.py` generalized to 1..256 bars with repeat-span sharing and optional identical-bar sharing. No `bgm_generator`.
- Layouts are the source's five optional combinations plus a bare two-channel `none`; `sub`+`reverb` is invalid (the ported generator is an `elif` chain).
- `pyxel-core` v3.0.6 git pin, playback only, `sdl2_static`.
- Audio publishes `StepPosition { slot, step }` (tick offsets → position); the shell builds the per-lane `StepView` (`Pitch`/`Rest`/`Hold`/`Drum`) from the open song. Audition resolves tone/instrument ids through the library handed to `AudioSystem::set_library` on open/new/library change.

## Piano strip, in one paragraph

Shell-owned, above the hint row, on every screen and overlay: three rows (range bars, sharps, white keys). Fixed five-octave keyboard 0..59 that never scrolls. The persisted input octave `0..=4` (default 2) marks the input band, exactly one octave: `12*o ..= 12*o + 11` (`0..=11` at 0, `48..=59` at 4). Note entry is a one-octave palette `C F V G B N J M K , L .` = c..b, taken verbatim from the source's `dict_playkey` middle row, so `Alt`+`Left`/`Right` reaches every octave instead of the source's 20-key three-row window. Click a key to audition, `<<`/`>>` or `Alt`+`Left`/`Right` to shift; clicks never write notes. Audition is refused during any playback. Melody bar from the song's `melo_lowest_note`, bass bar from the `BASE_HIGHEST_NOTE = 26` constant. Degradation below 30 rows: hints, then drum abbreviations, then bars; key rows never drop.

## Final state

- The manual pass ran from a temp cwd on the debug binary: launched with `audio ready`, all five tabs reached, generator set to 12 bars → "Generated song" (12 slots), tracker opened a shared pattern ("uses 2") and wrote `c2`/`d2`, Save As → "Saved", export → "Exported" with `export/music.json` beside `manual.bgmrat`, relaunch → Enter → "Loaded". It found and fixed an empty-Song-page arithmetic panic.
- Post-completion fixes (2026-12-12/13) after driving the real TUI:
  - Tracker lane headings sat 3 cells right of the data and drifted +1 per lane (`headings.join(" ")` over 13-cell fields, 20-cell prefix vs 17); fixed to an 18-cell prefix, exact field columns and a `|`-alignment test.
  - The confirm dialog was 3 rows tall for 3 content lines plus a 2-row border, so its options were clipped; text dialogs clipped their error line. Both now size to their content, with render tests.
  - The shared name editor truncated loaded values at 15 characters and cursor moves wrote the truncated value back. Names now load whole, typing is capped at 64 and accepts `A-Z` (spec lines 493/519 updated); only changed values dirty the song.
  - Song page pool replaced the `origin` yes/no column with `chord` (id) and `progression` (resolved name from `origin.params.chord`), and gained an `i` / `Info` read-only provenance popup (`src/ui/song/info.rs`): seed, progression, preset, timing, bass/drums/tones, melody flags, transpose, layout and chord spans.
  - Inserting or duplicating arrangement slots never extended `play_end`, so appended slots were skipped by the transport. Insert at/before `E`, or append while the range covered the whole arrangement, now grows `E` (spec seam 18 updated; three tests).
  - Release builds were fixed by seeding `target/release/build/pyxel-core-*/out/SDL2-2.32.10` from the debug tree (see Environment).
- Compressed-file manual pass (2026-12-13) drove the real binary under a Python `winpty` ConPTY: send keys with delays, strip ANSI, match squashed screen text (ratatui loses inter-word spaces between spans), and assert on the files on disk after exit.
- Keep `target/` intact (see the SDL extraction caveat below).
- Use the gate batch below from the repo root.

## Environment / build

- Windows 10, `x86_64-pc-windows-msvc`, Rust 1.99.1.
- VS 2019 BuildTools at `C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools`; `vcvars64.bat` present.
- cmake 4.1.1, curl, clang present.
- Build from a `vcvars64` shell; `pyxel-core` builds SDL2 with cmake/MSVC. Known-good gate batch:
  `printf '@echo off\r\ncall "C:\\Program Files (x86)\\Microsoft Visual Studio\\2019\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat" >nul\r\ncargo fmt --check || exit /b 1\r\ncargo clippy --all-targets -- -D warnings || exit /b 1\r\ncargo test\r\n' > .scratch/8bit-bgm-rat/tmp/gate.bat` then `cmd /c '<repo>\.scratch\8bit-bgm-rat\tmp\gate.bat'`.
- **SDL extraction caveat:** pyxel's build script extracts the SDL2 tarball with tar-rs, which fails on two unused `android-project-ant/` symlinks without Windows Developer Mode. The current `target/` holds an already-extracted, verified SDL2 2.32.10 in the pyxel-core `OUT_DIR`s. **Never `cargo clean` or delete `target/`.** A wiped target needs symlink privilege or the `sdl2_dynamic` fallback (SDL2 2.32.10 dev libraries are not installed).
- **Release builds:** each profile gets its own `OUT_DIR`, so a first `cargo build --release` hits the same extraction panic (2026-12-12). Fix: copy `target/debug/build/pyxel-core-<hash>/out/SDL2-2.32.10` into `target/release/build/pyxel-core-<hash>/out/` before building — the build script skips the download when that directory already exists. `target/release` now holds a seeded tree; the copy takes ~10 s (~76 MiB).
- If audio init fails or headless init panics, `audio::init()` catches it and yields the silent backend; editing and export keep working.

## Gotchas

- Do not port the Rust `bgm_generator`.
- `RcSound`/`RcChannel` are `Arc<Mutex<...>>`: `Sound::new()`, poison-safe lock, set, pass to `Channel::play`. No global sound bank.
- Compiled speed is `1` (120 ticks/second). The `notes` string is a token stream (`r`, `c3`, `c#3`), so slice/index by tokens; tone/volume/effect are 1 char per tick. Use per-step tick offsets, never `speed * bar`.
- Strip markers come from the single current step view (`Pitch`/`Rest`/`Hold`/`Drum`); do not recompute playhead maths in the UI, and do not add a fifth audio channel for preview.
- One dirty flag. Save writes the song (library included); templates are snapshots written by `Save from song` and applied by `Apply to song`, never opened as documents. No config reference, no Save Config As, no missing-config modal.
- Built-in progressions 0, 2, 4, 5 and 6 start chords mid-bar (steps 56, 104, 120, 124), so a pattern stores `chord_spans` (first item always at `loc 0`), never a single chord. Regeneration and one-bar generation must use the spans, and `check_melody` validates per span.
- Library deletion is checked only against the open song: tone ids and drum keys in pattern lane steps, ids in generator settings and `origin.params`. No cross-file scan; `.bgmrat-settings` is never scanned.
- Manual tests run in a temp cwd; the settings path is injectable so automated tests never `chdir`.
- Compression lives only in `storage::document`: `write` serializes pretty JSON + `\n` and gzips it before the atomic writer; `read` sniffs `1f 8b` and otherwise parses JSON as before. Do not add per-page compression or a second encoder.
- Decoding is single-member and capped at 64 MiB (`MAX_DECODED`, checked while reading through `take(cap + 1)`, then trailing bytes via `bufread::GzDecoder::into_inner`). Do not switch to `MultiGzDecoder` or decode-then-check-length.
- Never assert on the encoded bytes of a saved file: the contract is the decoded payload. The byte-stability tests decode before comparing. `flate2` is already in the dependency graph (pure-Rust `zlib-rs`/`miniz_oxide` via feature unification), so no new compiled crate or C toolchain is involved.
- Model serde is the wire contract: every lane object always writes `note` (`null` hold, `-1` rest, `":1"`…`":f"` drums); `tone`/`volume`/`gate` are omitted while inherited; `.bgmrat-settings` is `{"version":1,"piano_octave":2}` (Rust field `input_octave`); `origin.params` excludes `seed` and `bars`; keywords serialize via rename (`final_row` → `"final"`, `looping` → `"loop"`).
- Compiler fixture regeneration: `python tests/fixtures/generate_compile_expected.py --source C:/development/github/8bit-bgm-generator/src`; output must stay byte-identical (SHA-256 `9cff4ac6…`). The test suite never runs Python.
- Audio: one `audio::init()` per process (pyxel asserts on a second); call `AudioSystem::set_library` on open/new; the silent backend includes `seek_tick` in its playhead; the real-init test is `#[ignore]`. A runtime `set`/`play` failure stops all channels and disables audio (`AudioState::Failed`).
- UI: `SCREENS` is the registry of `(screen, title, render fn)` that both dispatch and the seam-1 test iterate; `App::draw` draws the shell chrome, content, exactly one strip, hints and the dialog; the mouse registry is rebuilt per frame and the last-registered rect wins. Keep `src/main.rs` at or under 100 lines.
- Songs rename/delete never touch the open document by design (story 2), so renaming the open song's file leaves `filename` and a later Save at the old name. Dirty prompts start focused on Cancel; Esc always cancels.
- `AGENTS.md` and `docs/` are untracked; `.scratch/8bit-bgm-rat/tmp/` holds scratch batch files and logs and is never committed.

## Outstanding

- `src/ui/app/tests/library.rs` is 417 lines (over the 400 test target, under the 600 ceiling). Split it by behavior family if it grows further.
- The pattern-info popup opens from the pool but can only be closed from the keyboard (`Esc`/`Enter`/`i`); `handle_mouse` ignores events while it is open.
- Everything else is closed: every feature in the applied specs and every ticket under `.scratch/*/issues/` is implemented, reviewed and gate-green, and `origin/main` matches local `main` at `d698b0c`.

## Suggested skills

- `tdd` — reducers, range ops, library editors, generator overlay wiring.
- `codebase-design` — module boundaries.
- `diagnosing-bugs` — `pyxel-core` / SDL / audio build failures.
- `code-review` — before declaring done.
- `implement` / `implement-spec` — ticket-by-ticket from `.scratch/`.
- `grilling` / `to-spec` / `to-tickets` — turning a vague format change into the compressed-file spec and tickets.
- `agent-launcher` — for delegated implementation slices.
