# Handoff — 8bit-bgm-rat

## Status

- Repo: `C:\development\github\games\8bit-bgm-rat`.
- Git: `.scratch/8bit-bgm-rat/spec.md` is tracked with uncommitted 2026-12-12 edits (`+49/−30`, review-clean; commit when appropriate); this handoff is tracked and updated today. `AGENTS.md` and `docs/` stay untracked.
- No `Cargo.toml` or `src/`; implementation has **not** started.
- The design is a single document: `.scratch/8bit-bgm-rat/spec.md` (`ready-for-agent`, 687 lines, 94 stories). It folds the approved plan (`8BIT_BGM_RAT_PLAN.md`) and the earlier shell-piano-strip spec; both are deleted.
- Three parity audits (generator, tracker, spec consistency) ran against the spec on 2026-12-10; every high- and medium-severity finding was applied: drum/rhythm data contract, defaults conversion, bass/validation algorithms, tracker editing contract, tick-token slicing model, and the consistency fixes.
- A source-parity gap review (2026-12-10, against `8bit-bgm-generator` and `pyxel-tracker`) applied its findings to the spec: compiled tick units (`speed / step_den` ticks), fixed 16-step row list with paste overflow, tracker transport slot anchor and `start_tick` seek, tone editor default tone and name editing, dialog keys, status-line messages, strip preview cut, compiler `shorten`, RNG draw site, 16-semitone chord window, sub quarter-note gate, one-bar generation details, a Rebuild accompaniment action, bass/drum `name`, chord-mask/base and repeat validation, and labelled undo/Beat divergences.
- A gap review (2026-12-11, against both references) applied 16 findings to the spec — 0 P0, 3 P1, 13 P2 — covering the `first_in_chord` leap restriction, range-mode `Backspace`, repeat-span drums, generated-row timing, forward `repeat` rejection, `check_melody` sub tones, sub re-roll on rebuild, overlay preset selection, the 17-cell rhythm, instrument-sweep range, integer BPM, inherited-field edit baselines, wave `Backspace`, tone-edit undo granularity, and the tracker key bindings.
- An editor-completeness pass (2026-12-11) closed every Library editor: hex instrument keys `1..=15` (`":a"`..`":f"`), creation defaults for Presets and Chords (plus Bass/Drums/Rhythms/Tones/Instruments), the Drum/Bass/Rhythm/Tone/Instrument field schemes, `P` previews for Drum/Bass/Rhythm rows, `Space` audition with the tone/instrument preview-tone rules, instrument Reset key-collision reassignment, rhythm start-with-onset save validation, and reference guards on instrument key edits.
- All six design items from the previous handoff were closed in `spec.md` on 2026-12-12 by applying their recommendations. Generator overlay keys, one audition-note rule, zero-tone load/save/compile validation, the shared Library form-row/name-editor rule, Chords `bars` editing/refusals, and generation-only song defaults are decided. Three read-only review rounds fixed every finding; the final round reports no defects (`correct`, confidence 0.85).
- No implementation tickets exist yet. `docs/agents/issue-tracker.md` expects `.scratch/8bit-bgm-rat/issues/NN-*.md`; the spec's 10 implementation steps are the current work breakdown.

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
- `C:\development\github\8bit-bgm-generator\src\generator.json`, `rhythm.json`, `tones.json`, `patterns.json` — built-in library source data, to be copied into `assets/defaults/`.
- `C:\development\github\pyxel-tracker\editor.py` — tracker layout, `dict_playkey`, note entry, drum-key entry, tone editor, params popup, piano strip.

## Locked decisions

- Rust + `ratatui` + `crossterm`. Tabs `Songs`, `Configs`, `Song`, `Library`, `Export`.
- Tracker, generator, help and all dialogs are **content-area**; status line, tabs, piano strip and hints stay visible.
- Four file kinds in the cwd: `<name>.bgmrat` (self-contained: embeds its whole library), `<name>.bgmrat-config` (optional template, no reserved name), `.bgmrat-settings`, `export/music.json`. Built-in libraries are compiled in; no `default.bgmrat-config` on disk.
- **No MIDI.** No `midir`, no port, no MIDI state, no MIDI file export. Note entry is the computer keyboard; audition is mouse.
- Patterns are 16-step definitions; the arrangement stores id references; editing a pattern updates every referencing slot.
- A pattern has four channel lanes but a step stores five named lane objects (`melody`, `bass`, `sub`, `drums`, `reverb`), so data survives a layout change. Only active lanes play; the tracker shows active lanes first, then inactive ones dimmed.
- Generator is a Rust port of `generator.py` generalized to 1..256 bars with repeat-span sharing and optional identical-bar sharing. No `bgm_generator`.
- Layouts are the source's five optional combinations plus a bare two-channel `none`; `sub`+`reverb` is invalid (the ported generator is an `elif` chain).
- `pyxel-core` v3.0.6 git pin, playback only, `sdl2_static`.

## Piano strip, in one paragraph

Shell-owned, above the hint row, on every screen and overlay: three rows (range bars, sharps, white keys). Fixed five-octave keyboard 0..59 that never scrolls. The persisted input octave `0..=4` (default 2) marks the input band, exactly one octave: `12*o ..= 12*o + 11` (`0..=11` at 0, `48..=59` at 4). Note entry is a one-octave palette `C F V G B N J M K , L .` = c..b, taken verbatim from the source's `dict_playkey` middle row, so `Alt`+`Left`/`Right` reaches every octave instead of the source's 20-key three-row window. Click a key to audition, `<<`/`>>` or `Alt`+`Left`/`Right` to shift; clicks never write notes. Audition is refused during any playback. Melody bar from the song's `melo_lowest_note`, bass bar from the `BASE_HIGHEST_NOTE = 26` constant. Degradation below 30 rows: hints, then drum abbreviations, then bars; key rows never drop.

## Immediate next actions

1. `todo` init with the spec's 10 implementation steps.
2. Scaffold `Cargo.toml` + `src/main.rs` with the spec's dependency list (no `midir`); define the audio trait early, implement in step 6.
3. Build from a `vcvars64` shell immediately and settle SDL2/bindgen/MSVC before writing more.
4. Implement in order: model → storage → compiler → generator → audio → UI shell (with the strip) → Song/overlays → Library → integration.
5. Verify with the spec's seams and gate. Manual pass in a temp cwd.

## Environment / build

- Windows 10, `x86_64-pc-windows-msvc`, Rust 1.99.1.
- VS 2019 BuildTools at `C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools`; `vcvars64.bat` present.
- cmake 4.1.1, curl, clang present.
- Build from a `vcvars64` shell; `pyxel-core` builds SDL2 with cmake/MSVC.
- If `sdl2_static` fails, switch to `sdl2_dynamic` + SDL2 2.32.10 dev libraries. If audio init fails or headless init panics, catch it, set `audio unavailable`, keep editing and export working.

## Gotchas

- Do not port the Rust `bgm_generator`.
- `RcSound`/`RcChannel` are `Arc<Mutex<...>>`: `Sound::new()`, poison-safe lock, set, pass to `Channel::play`. No global sound bank.
- Compiled speed is `1` (120 ticks/second). The `notes` string is a token stream (`r`, `c3`, `c#3`), so slice/index by tokens; tone/volume/effect are 1 char per tick. Use per-step tick offsets, never `speed * bar`.
- Strip markers come from the single current step view (`Pitch`/`Rest`/`Hold`/`Drum`); do not recompute playhead maths in the UI, and do not add a fifth audio channel for preview.
- One dirty flag. Save writes the song (library included); templates are snapshots written by `Save from song` and applied by `Apply to song`, never opened as documents. No config reference, no Save Config As, no missing-config modal.
- Built-in progressions 0, 2, 4, 5 and 6 start chords mid-bar (steps 56, 104, 120, 124), so a pattern stores `chord_spans` (first item always at `loc 0`), never a single chord. Regeneration and one-bar generation must use the spans, and `check_melody` validates per span.
- Library deletion is checked only against the open song: tone ids and drum keys in pattern lane steps, ids in generator settings and `origin.params`. No cross-file scan; `.bgmrat-settings` is never scanned.
- Manual tests run in a temp cwd; the settings path is injectable so automated tests never `chdir`.
- `.scratch/8bit-bgm-rat/spec.md` has uncommitted 2026-12-12 edits; commit when appropriate. `AGENTS.md` and `docs/` are untracked.

## Not yet written

- Implementation tickets: `.scratch/8bit-bgm-rat/issues/NN-*.md`, one per spec implementation step, each with a `Status:` line. Until they exist, work comes straight from the spec's Implementation order section.
- `Cargo.toml`, `src/`, `assets/defaults/`, `tests/fixtures/`.

## Suggested skills

- `tdd` — compiler parity, generator invariants, storage/save, strip geometry.
- `codebase-design` — module boundaries.
- `diagnosing-bugs` — `pyxel-core` / SDL / audio build failures.
- `code-review` — before declaring done.
- `implement` / `implement-spec` — ticket-by-ticket from `.scratch/`.
- `agent-launcher` — for delegated implementation slices.
