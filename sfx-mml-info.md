# SFX tab with MML input and tracker editing — feasibility research

Date: 2026-12-18 (revised). Scope: research only; no code was changed.

> **Revision note:** the first pass assumed MML was a generic dialect needing a
> custom parser/validator and missed that the pinned `pyxel-core` dependency has a
> native MML parser and playback API. Pyxel's own MML grammar is the authoritative
> SFX asset contract; this revision corrects the primer, mapping, lossy list,
> recommendation and decisions accordingly.

## Verdict

Feasible, and the asset contract is already defined by the dependency. The app's
purpose is producing pyxel assets: compiled music JSON (already exported by the
Export tab) plus **MML strings for SFX**. `pyxel-core` 3.0.6 (pinned rev
`66c3a9f48fa9038f9bde0278f0b44f28bd9af47b`, `Cargo.toml:16`, `Cargo.lock:1929-1932`)
parses and plays native pyxel MML, so no custom MML parser or validator is needed
for the asset format.

The app itself still has no MML support and no multiline text widget, but the model
primitives (`LaneNote`, `LaneStep`), the tick compiler's channel/voice machinery,
and the `Audio::play` seam are reusable. Recommended architecture: a **dedicated SFX
tab with its own small model, editor and playback kind**, with the **pyxel MML text
pane as authoritative source of truth** (validated via `Sound::set_mml`, played via
the pyxel MML playback path) and an optional grid-edit mode for the
tracker-representable subset. Details are in [Recommendation](#recommendation).

## Finding: Pyxel native MML is the SFX asset contract

- **Goal:** output pyxel assets — music JSON (Export tab today) and MML strings for
  SFX. The SFX asset format is therefore pyxel's exact native MML, not a generic or
  repo-defined dialect.
- **pyxel-core 3.0.6 has a native MML parser in the pinned dependency**
  (`C:\Users\dana_\.cargo\git\checkouts\pyxel-6764657844044efe\66c3a9f\crates\pyxel-core\src\`):
  - `Sound::set_mml(code: &str) -> Result<(), String>` is public
    (`sound.rs:217-224`), parses via private `parse_mml`
    (`mml_parser.rs:57-61`), stores commands on the sound and bumps
    `command_revision`. Errors are formatted `MML:<pos>: <message>`
    (`mml_parser.rs:46-48`). It can be called on a fresh `Sound::new()` purely to
    validate a string without playing it.
  - `Sound::clear_mml()` exists (`sound.rs:225-229`).
  - `Channel::play_mml(code, start_sec, should_loop, should_resume)` is public
    (`channel.rs:135-148`): builds a fresh `Sound`, calls `set_mml`, validates tones,
    and plays. `Channel::play_sound(sound, start_sec, should_loop, should_resume)`
    is public too (`channel.rs:122-133`), so `set_mml` + `play_sound` is the
    two-step equivalent. `validate_tones` requires the global `pyxel::tones()` bank
    to be non-empty whenever a sound contains notes (`channel.rs:170-176`,
    `sound.rs:317-326`).
  - Old MML was removed in pyxel 3.0; one grammar remains
    (`docs/design/design-decisions/public-contract-python.md:7-19`). The legacy
    `Sound::set(note_str, tone_str, volume_str, effect_str, speed)` (compact
    `c0..b4` / `tspn0-9` / `0-7` / `nsvfhq` format, `sound.rs:82-103`) is a
    separate, older API that also still exists on `Sound`; both coexist.
- **The app does not use pyxel's MML path today.** `src/audio/pyxel_backend.rs:51-59`
  `PyxelSink::set` calls the legacy `Sound::set(notes, tone_str, volume_str,
  effect_str, speed)` with a compiled channel's fields. `src/audio/player.rs` and
  `src/audio/mod.rs` carry only compiled-song playback (`Audio::play` takes
  `&CompiledSong`). Supporting native MML playback means adding a path in the audio
  seam — `Sink`/`Player` in `player.rs`, `PyxelSink` in `pyxel_backend.rs`, and the
  `Audio` trait in `mod.rs` — that builds a `Sound`, calls `set_mml`, and plays it
  on a channel (or calls `Channel::play_mml` directly).
- **Validation story:** `Sound::set_mml(code).is_ok()` is the canonical validator for
  SFX MML; errors are pyxel's own `MML:<pos>: <message>` strings. A custom validator
  is only needed if we add grid-conversion checks that are *stricter* than pyxel's
  grammar (i.e., representability in the tracker grid).

## Research findings (verified)

### 1. No MML support exists in the app today

- `Cargo.toml:6-17` depends on `ratatui`, `serde`, `serde_json`, `flate2`, `rand`,
  `rand_xoshiro`, `thiserror`, `anyhow`, `pyxel` (`package = "pyxel-core"`, git rev
  `66c3a9f48fa9038f9bde0278f0b44f28bd9af47b`, features `["sdl2_static"]`), `rustls`,
  `rcgen`. There is no app-side MML parser, no `textarea`/`tui-textarea` crate, and
  no clipboard crate.
- A case-insensitive search of `src/`, `Cargo.toml` and `README.md` for `mml` finds
  nothing in the app's own code. No app parser, MML strings, converter or MML export
  exists. (The dependency's parser is unused by the app.)
- The only text-editing widget is the single-line `TextField`
  (`src/ui/widgets/text_field.rs:1-254`), limited to `NAME_MAX_CHARS = 64`
  (`text_field.rs:10`) with a `Name`/`Pattern` charset and single-line key handling
  (`text_field.rs:99-148`).

### 2. Song and tracker model constraints

- Pattern length is fixed: `PATTERN_STEPS = 16` (`src/model/song.rs:16`).
  `Pattern` has `id`, `name`, `chord_spans`, optional `layout`, optional `origin`
  and `steps` (`src/model/song.rs:160-170`).
- Note model (`src/model/note.rs`):
  - `NOTE_MIN = 0`, `NOTE_MAX = 59` (`note.rs:13-15`), i.e. 60 pitches, rendered as
    `C0`..`B4` (uppercase sharp spellings, `note.rs:40-48`; compiled stream uses
    lowercase sharp names `c0`..`b4`, `voice.rs:180-184`).
  - `STEP_DENOMINATORS = [4, 6, 8, 12, 16, 24, 48]` (`note.rs:18`).
  - `SONG_SPEEDS = [360, 312, 276, 240, 216, 192, 168, 156]` (`note.rs:21`).
  - Step speed override range `STEP_SPEED_MIN..=STEP_SPEED_MAX = 120..=432`
    (`note.rs:24-26`).
  - `bpm(speed) = 28800 / speed` (integer truncation, `note.rs:33-36`).
  - `LaneNote = Hold | Rest | Pitch(0..=59) | DrumKey(1..=15)` (`note.rs:119-129`);
    JSON spellings `null`, `-1`, number, `":<hex>"` (`note.rs:148-190`).
- `LaneStep { note, tone: Option<ToneId>, volume: Option<u8>, gate: Option<u8> }`
  (`src/model/step.rs:45-58`); `Step` has optional timing overrides `speed`,
  `meter`, `step` plus five lanes (`step.rs:124-137`). Overrides persist forward
  within a pattern until changed; `None` inherits.
- Validation (`src/model/validation/step.rs:9-70`): step speed `120..=432`; meter
  one of nine legal meters; step denominator one of the seven; lane `tone` must
  exist in the song library; `volume` in `1..=7`; `gate` in `1..=16`; drum key must
  have an instrument in the library; pitch `0..=59`.
- Layout (`src/model/layout.rs`): six legal layouts; melody and bass are always
  active; at most two optional lanes; `sub` and `reverb` cannot both be active
  (`layout.rs:1-14`, `layout.rs:62-145`). `Layout::channel` maps lanes to compiled
  channels 0..3 (`layout.rs:103-114`); `display_lanes` produces the four tracker
  columns (`layout.rs:119-135`).
- Meter is validated but **not used by compilation**: `compile_slots` reads only
  `speed`, `step` and lane data (`src/tracker/compile.rs:116-166`). No occurrence of
  `meter` in `compile.rs`, `voice.rs`, `compiled.rs` or `audio/mod.rs`. (Meter is
  used for generator timing/display metadata, e.g. `src/generator/mod.rs:62-77`.)

### 3. Compiler and playback seams

- `compile(song: &Song)` (`src/tracker/compile.rs:45`) and
  `compile_pattern(song: &Song, pattern: &Pattern)` (`compile.rs:83`) both funnel
  into `compile_slots(song, &[SlotRows])` (`compile.rs:93`). Compiler needs the
  song for `song.generator.{speed,step}` defaults and `song.libraries` (tones,
  instruments); it also rejects an empty tone library (`compile.rs:45-50`).
- Tick math (`compile.rs:116-145`):
  - `note_len = speed * (48 / step_den)` (fractional raw length).
  - Per-row ticks emitted use a running `carry`: `floor((carry+note_len)/48) -
    floor(carry/48)`, so ticks per step ≈ `speed / step_den`.
  - 120 ticks per second (`compiled.rs:53`, `compile.rs:141-143`); BPM =
    `28800 / speed` (`note.rs:33-36`).
  - Compile resets timing defaults per pattern slot (`compile.rs:112-128`), and
    resets channel state when the effective layout changes.
- `CompiledSong` (`src/tracker/compiled.rs:50-60`): four channels of
  `{notes, tone, volume, effect, speed}` strings (`compiled.rs:8-22`),
  `step_tick_offsets`, `slot_tick_offsets`; `slice()` returns a tick range
  (`compiled.rs:72-...`). A non-empty arrangement always yields four channels
  (`compiled.rs:50-52`).
- Audio seam: `Audio::play(&CompiledSong, start_slot, end_slot, slice_start_tick,
  seek_tick, looped)` (`src/audio/mod.rs:52-60`). `AudioSystem::play_slots` is a
  convenience for slot playback (`audio/mod.rs:125-134`). A one-slot
  `CompiledSong` with `start_slot = 0, end_slot = 0` is already how the tracker
  plays: `start_tracker_playback` compiles via `compile_pattern`, passes the `<<`
  row tick as `slice_start_tick` and the cursor offset as `seek_tick`, with
  `looped = true` (`src/ui/operations/app_state_ops.rs:45-83`, `app.audio.play` at
  line 73). The Library preview likewise compiles a temporary `Pattern` and plays
  it as one slot (`src/ui/library/preview.rs:267-282`).

### 4. Existing tracker UI is tightly coupled to `app.song`

`src/ui/tracker/**` is a content-area overlay for a song `PatternId`:

- `TrackerState` holds `pattern_id`, `anchor`, `column`, `cursor_step`, `lanes`,
  range anchor, start row, tone editor, params popup and spans editor
  (`src/ui/tracker/mod.rs:37-60`). `TRACKER_ROWS = PATTERN_STEPS + 1` (grid plus
  non-editable pad row, `mod.rs:37`).
- Rendering and resolution read `app.song` and the pattern (`src/ui/tracker/render.rs:34`;
  `src/ui/tracker/resolve.rs`; `mod.rs:111-148`, `mod.rs:150-167`).
- Edits route through `OperationRequest` (`SetStepLaneNote`, `ClearStepLane`,
  `ClearStepTiming`, etc.) in `src/ui/tracker/grid/edit.rs:19-74`; tone, params,
  spans and range editing push `app.push_undo()` and mark the song edited
  (`tone.rs:341-347`, `params.rs:95`, `spans.rs:277`, `range.rs:180-209`).
- Song-only features in the tracker: chord-span editor (`spans.rs`), regeneration
  and rebuild (`grid.rs:176-191`), params popup speed/beat/step/layout
  (`params.rs`), tone editor mutating the song library (`tone.rs`), arrangement
  anchor and undo/redo of `Song` snapshots (`mod.rs:111-120`, `playback.rs`).
- Grid keys (`src/ui/tracker/grid.rs:64-210`): arrows, note palette
  `c f v g b n j m k , l .` (current input octave), Space hold, `-`/`r`/`R` rest,
  Backspace clear, F8/Shift+S range anchor, Ctrl+C/V copy/paste, Ctrl+O/I transpose,
  Ctrl+Enter `<<` start row, Enter transport, Tab tone editor, `;`/`@` params,
  Ctrl+R regenerate, Ctrl+E regen overlay, Ctrl+B rebuild, Ctrl+K spans, Ctrl+Z/Y
  undo/redo, Esc close. Numeric/hex entry on drums lane; the drums lane refuses
  pitched notes (`grid.rs:252-282`, `write_note` returns early on `Lane::Drums`).
  Playback blocks note/drum/rest writes while running (`grid.rs:256-259`).

### 5. Tab integration points

- `Tab` enum: `Songs, Configs, Song, Library, Export, Chat`
  (`src/ui/screen.rs:17-24`); `Tab::ALL` has 6 entries on Windows and 5 elsewhere
  (`screen.rs:27-45`). `Screen` has the six tab screens plus `Tracker`, `Generator`,
  `Regeneration`, `Help` (`screen.rs:87-99`). `COMMON_SCREENS` is 9 entries; `SCREENS`
  is 10 on Windows, 9 elsewhere (`screen.rs:119-165`). `Screen::tab()` maps overlay
  screens to `Tab::Song` (`screen.rs:170-181`).
- Input routing: `handle_key` (`src/ui/input.rs:23-182`) intercepts Chat input before
  the shell `?`/`[`/`]` handling when `chat_owns_input()` is true
  (`input.rs:129-135`, `input.rs:210-214`). Bare `[`/`]` switch tabs only when not
  Shift-modified (`input.rs:162-168`). Page keys dispatch per tab (`input.rs:184-206`).
  `set_tab` has Chat activation (`src/ui/app.rs:231-247`); `MouseAction::Tab` and
  clickable labels come from `shell::tab_rects` (`src/ui/shell.rs:86-...`;
  `src/ui/mouse.rs:58-...`).
- Help topics (`src/ui/help_topics*.rs`) and `README.md:25-32` document tab order and
  counts. Tests pin the current shape: `src/ui/app/tests/chat.rs:124-127` asserts
  `Tab::ALL.len() == 6`, `Tab::ALL[5] == Tab::Chat`, label and `Screen::Chat`;
  `src/ui/shell.rs:210-217` asserts tab rects order; `src/ui/app/tests/input.rs:36`
  cycles all tabs. Adding a tab requires updating these counts/order tests and docs.

### 6. Paste / multiline input

- Terminal setup enables raw mode, alternate screen and mouse capture but **not**
  bracketed paste (`src/main.rs:73-76`); restore disables raw mode, leaves alternate
  screen and mouse capture (`main.rs:47-56`). `DisableBracketedPaste` would be needed
  on restore if enabled.
- Event loop handles only `Event::Key` and `Event::Mouse`; everything else,
  including `Event::Paste`, is ignored (`src/ui/session.rs:32-41`).
- There is no multiline input widget or dependency. A pasted MML string needs either
  a new custom multiline editor (building on the existing `TextField` editing
  conventions) or a new dependency (e.g. `ratatui-textarea`, compatible with the
  repo's `ratatui = "0.30.2"` per prior research; verify at implementation time).

### 7. Precedents worth reusing

- **Chat tab owns printable input:** `input.rs:129-135` calls `chat::key` before
  shell `?`/`[`/`]` when `chat_owns_input()`; `chat::key` dispatches by focus
  `Input -> SessionId -> Transcript` (`src/ui/chat/input.rs:102-145`,
  `src/ui/chat/state.rs:19-40`). With Input focused, printable keys including `?`,
  `[`, `]` type; with Transcript focused they keep shell meanings. Global Ctrl
  shortcuts and dialogs/help run earlier and still win.
- **Library preview:** temporary one-pattern compilation and playback without
  mutating the song or marking it dirty (`src/ui/library/preview.rs:1-5`,
  `preview.rs:267-282`, `PlaybackKind::Preview` in `src/ui/playback.rs:18-23`,
  `playback.rs:180-183`).
- **Transport state:** `PlaybackKind { Stopped, Song, Tracker, Preview }`
  (`src/ui/playback.rs:18-23`); `effective_bpm` (`playback.rs:45-74`),
  `stop_transport` (`playback.rs:117-129`), `refresh_playback_view`
  (`playback.rs:164-196`), `step_view` (`playback.rs:200-...`) all branch on the
  kind and currently assume a song/preview pattern exists.

## Pyxel MML primer (authoritative dialect)

The authoritative grammar for this feature is **pyxel's native MML** as documented
in the pinned checkout at
`C:\Users\dana_\.cargo\git\checkouts\pyxel-6764657844044efe\66c3a9f\docs\mml-commands.md`
(33 lines; generated from `web/mml-studio/mml-commands.json`), with dispatch in
`crates/pyxel-core/src/mml_parser.rs:87-141` and slot parsers at `:995-1085`.
Ranges/defaults are the parser constants (`mml_parser.rs:7-19`):
`RANGE_GE0`, `RANGE_GE1`, `RANGE_QUANTIZE = (0,100)`, `RANGE_VOLUME = (0,127)`,
`RANGE_OCTAVE = (-1,9)`, `RANGE_LENGTH = (1,192)`; defaults `T=120`, `Q=80`, `V=100`,
`O=4`, `L=4`, tone `0`.

| Pyxel MML | Meaning | Range / default |
|---|---|---|
| `T<bpm>` | Tempo | BPM >= 1, default 120 |
| `Q<percent>` | Gate time percent (100 = no gap, 0 = silent) | 0-100, default 80 |
| `V<vol>` | Volume | 0-127, default 100 |
| `K<semitones>` | Transpose | any integer, default 0 |
| `Y<cents>` | Detune | any integer cents, default 0 |
| `@<tone>` | Select global tone-bank index | >= 0, default 0; initial tones 0 Triangle, 1 Square, 2 Pulse, 3 Noise |
| `@ENV<slot> { init_vol, dur_ticks, vol, ... }` | Define+select envelope slot | slot >= 1; slot 0 disables (cannot define); ticks are 1/48 quarter note |
| `@VIB<slot> { delay_ticks, period_ticks, depth_cents }` | Define+select vibrato slot | slot >= 1; slot 0 disables |
| `@GLI<slot> { offset_cents, dur_ticks }` | Define+select glide slot; `*` for offset = difference from previous note, `*` for dur = note duration | slot >= 1; slot 0 disables |
| `O<-1..9>` | Octave (`O4` A = 440 Hz) | default 4 |
| `<`, `>` | Octave down/up by 1 (clamped errors at -1/9) | |
| `L<len>` | Default note/rest length | 1-192, divisors of 192 only; default 4 |
| `C D E F G A B` | Notes; optional length suffix (`F16`) | |
| `R` | Rest; optional length suffix (`R8`) | |
| `#` or `+` | Sharp (after note) | |
| `-` | Flat (after note) | |
| `.` | Dotted note/rest, repeatable | |
| `&` | Tie same pitch / legato different pitch; length-only form `C4&16` | |
| `[ ... ]<count>` | Repeat section; positive count = total plays, 0/omitted = indefinite; nested supported | |
| whitespace | Ignored (`skip_whitespace`, `mml_parser.rs:781-785`) | |

**Notable absences from pyxel MML:**

- **No general instrument definitions.** Tones are runtime `Tone` objects in a
  global tone bank (`crates/pyxel-core/src/tone.rs`); MML only selects an index via
  `@n`. There is no `@0 { ... }` wavetable/ADSR instrument block. The only
  instrument-like definition blocks are the `@ENV` / `@VIB` / `@GLI` slots.
- **No macros / named sequences, no channel/track syntax, no song/header metadata.**
  One MML string defines one voice / one `Sound`. Multi-channel output means
  multiple independent MML strings (one per channel).
- **Old MML removed in pyxel 3.0** (`docs/design/design-decisions/public-contract-python.md:7-19`).

**Third-party MML dialects** (PMD/MML, MDSDRV, ctrmml/ctrmml reference, mml-guide)
share surface syntax but differ substantially, e.g. `oN`/`lN`/`vN`/`tN` often
lowercase, `@N` selects instruments defined by `@` blocks, tracks separated by `;`
or lines, macros, panning/effect commands. Background/reference only:

- <https://mml-guide.readthedocs.io/basics>
- <https://mml-guide.readthedocs.io/structure>
- <https://github.com/superctr/ctrmml/blob/master/mml_ref.md>

Pasted third-party MML must be translated into pyxel grammar or rejected with a
clear error; it is not directly valid pyxel MML.

## Mapping pyxel MML <-> tracker/SFX model

Comparing pyxel MML directly against the tracker model (proposal, not current code):

| Pyxel MML | Tracker model | Mismatch / notes |
|---|---|---|
| One MML string = one voice | One compiled channel | Up to 4 transport channels (`CHANNELS = 4`, plus reserved audition); 4 independent MML strings max for four-voice SFX; no layout/lane semantics. |
| `O -1..9` + note name/accidentals | `LaneNote::Pitch(0..=59)` = `C0`..`B4` | Pyxel octaves -1..9 (11 octaves, 132 semitones-ish) vs tracker's 5 octaves (60 pitches, `note.rs:13-15`). Out-of-range octaves/pitches unrepresentable in grid. Flats are accepted by pyxel (`-`) and map to the same pitch as the adjacent sharp; spelling is lost on canonical export unless preserved in text mode. |
| `L<1..192 divisor of 192>`, per-note suffix, dots | Step grids `STEP_DENOMINATORS = [4,6,8,12,16,24,48]`, 16 rows/page (`PATTERN_STEPS = 16`) | Pyxel lengths are any divisor of 192 in 1..=192 vs 7 grid denominators; dotted/odd lengths need quantization or rejection. 16-row pages fixed in tracker. |
| `T<bpm>` (>= 1, default 120) | Raw `speed` 120..=432 = ~67..240 BPM (`bpm = 28800/speed`, `note.rs:33-36`); `SONG_SPEEDS` 8 values | Pyxel accepts any BPM >= 1; tracker speed only 120..=432 and truncates BPM. **Proposal: SFX model uses BPM directly** (no speed field); grid timing derives from BPM + step denominator. |
| `V<0..127>` (default 100) | `LaneStep.volume: 1..=7` | 128-step scale vs 7-step; 0 and 8..127 unrepresentable in grid. |
| `Q<0..100%>` (default 80) | `LaneStep.gate: 1..=16`, compiler `quantize = gate/16.0` (`compile.rs:155-156`) | 1% granularity over 0-100 vs 16 discrete gates; sub-1/16 gates unrepresentable in grid (0 = silent in pyxel; tracker min 1). |
| `@<tone index >= 0>` | Library `ToneId` / drum `DrumKey` | **Different concepts.** Pyxel `@n` indexes the runtime tone bank; initial 0-3 are Triangle/Square/Pulse/Noise. App `ToneId` is an entry in the song library compiled via legacy `tone` strings. For pyxel MML assets use `@0`..`@3` unless runtime tones are configured; do not equate `ToneId` with `@n` naively. |
| `K<semitones>`, `Y<cents>` | none | No tracker cell storage. |
| `@ENV n {...}`, `@VIB n {...}`, `@GLI n {...}` (define + select slot) | none | No tracker cell storage; slots are channel-level state. |
| `R` rest | `LaneNote::Rest` | |
| `&` tie / hold | `LaneNote::Hold` after first step | Only when the tie crosses step boundaries; grid tie semantics are step-based. |
| `[...]<count>` repeats | Expanded rows or stored pattern repeats | Tracker has no repeat syntax; expansion is semantic, not byte-preserving. |
| Pitch `Pitch`/`DrumKey` | — | Pyxel MML has no drum-key concept; drums are noise tone `@3` or another tone, not `DrumKey(1..=15)`. |
| Meter/bar lines | meter validated but unused by compiler | No MML equivalent; timing comes from BPM + lengths. |

### Timing examples

- Tracker: `bpm = 28800 / speed`; speed `240` -> 120 BPM.
- At speed `240`, step denominator `16`: `note_len = 240 * (48 / 16) = 720` raw
  ticks; per step `720 / 48 = 15` ticks; 16 steps = 240 ticks = 2.0 s at 120
  ticks/s, matching one 4/4 whole note at 120 BPM across a 16-step page.
- Pyxel MML is length-based, not row-based: `T120 L4 C D E F` is four quarter notes
  (one 4/4 bar) in one string. Mapping to a 16-step page at 16th-note grid uses
  `L16` notes; any MML length whose tick duration doesn't align with the chosen grid
  is not grid-representable.
- A 16-step page at `l16`/step denominator 16 is one bar of four quarter-note beats
  when each step is a 16th note. Longer patterns concatenate pages; timing resets
  per pattern slot in the existing compiler (`compile.rs:112-128`), so an SFX
  compiler entry point should take explicit defaults and rows instead of requiring a
  `Song` (see below).

## Lossy / unrepresentable features

Two distinct categories:

**A. Pyxel MML features the tracker model cannot store** (valid pyxel MML, not
grid-representable; requires pass-through mode, channel-level directives in the SFX
model, or rejection/quantization warnings during grid conversion):

- `@ENV` / `@VIB` / `@GLI` slot definitions and switches (channel-level state, no
  cell storage).
- `K` transpose and `Y` detune (custom per-channel pitch commands; pyxel detune and
  transpose are not tracker cell fields).
- Octaves/pitches outside `C0..B4` (pyxel `O -1..9` vs tracker 60 pitches).
- Arbitrary `L` lengths (1..192 divisors of 192, dots, `&` length-only ties) that do
  not land on the chosen step grid; `STEP_DENOMINATORS` offers
  `[4,6,8,12,16,24,48]`.
- Volume 0 and 8..127 (tracker lane volume is 1..=7).
- Gate percentages outside the 16 tracker gate values (`0..100%` vs `gate 1..=16`).
- BPM values outside ~67..240 (tracker speed `120..=432` truncates BPM).
- More than 4 simultaneous voices/channels (pyxel can allocate extra channel
  objects at runtime, but the app's transport seam has 4 channels + 1 audition).
- Original formatting, comments, loop/macro source, measure structure, flats and
  enharmonic spelling: parse -> model -> export is semantic, not byte-preserving
  (unless pass-through mode keeps text verbatim).
- Drum keys: pyxel MML has no `DrumKey` concept; `@3` noise or a tone is not a
  drum key.

**B. Third-party MML dialect features pyxel itself rejects** (must be translated or
dropped before validation; `Sound::set_mml` will error):

- Instrument/wavetable/ADSR definition blocks such as `@0 { ... }` or `@N` macro
  definition ("pyxel" `@n` only selects from the runtime bank; `{...}` is only valid
  after `@ENV`/`@VIB`/`@GLI` with a slot number).
- Macros / named sequences / `$`-style substitutions.
- Header/meta directives (`#title`, `#tempo`), channel markers, track separators
  (`;`, multiple lines as multiple tracks).
- Hardware-specific effects (pan, echo, reverb, pitch-bend commands, LFO commands
  beyond `@VIB`, hardware envelopes beyond `@ENV`), tempo change semantics not in
  the pyxel table, `O`/`L`/`V` values out of pyxel's ranges.
- Lowercase note/command syntax if dialect-specific (pyxel uses uppercase commands
  and `C D E F G A B`/`R`; verify exact case acceptance against parser if pasting
  lowercase third-party text; treat as needing normalization).

## Recommendation

### Decision summary

Build **C: a dedicated SFX tab and SFX tracker** (still recommended), but make the
**MML text pane authoritative** and use pyxel's native grammar and parser as the
asset contract:

- **Canonical output must be valid pyxel MML** — validated by
  `Sound::set_mml(code)` (errors surfaced verbatim as `MML:<pos>: <message>`), played
  through a new pyxel MML path in the audio seam.
- **Pass-through mode (default for pasted/imported MML):** paste text -> validate via
  `Sound::set_mml` -> play via the pyxel MML playback path -> copy/export unchanged.
  Lossless for the full pyxel feature set (ENV/VIB/GLI, K/Y, full octaves, all
  `L` lengths, V 0..127, Q 0..100, any BPM >= 1, repeats/ties formatting preserved
  as text).
- **Optional Grid-edit mode:** structured tracker editing for the
  tracker-representable subset. Converting grid -> MML emits canonical pyxel MML;
  converting MML -> grid warns/refuses when directives cannot be held by the grid.
  Two options for effects/unrepresentable directives in the model:
  1. **Reject conversion** (predictable; strict subset) — treat grid mode as
     editing a projection of the text and refuse to convert while unsupported
     directives are present.
  2. **Preserve channel-level directives in the SFX model** and re-emit them on
     export — keep a per-channel raw/directive region (`@ENV`/`@VIB`/`@GLI`, `K`,
     `Y`, or unrecognized-but-valid pyxel commands) alongside grid cells, so grid
     edits don't destroy them. Recommended if grid edits are expected on real SFX.
- **Model in pyxel-natural units where possible:** BPM directly (not tracker speed),
  volume 0..127, gate 0..100 (or 0..16 grid cells with display conversion), `@` tone
  bank index 0..3 (or configured runtime bank), pyxel octaves. Decide range policy
  for octave/length vs tracker limits (recommended: SFX grid allows pyxel's ranges
  and does not inherit tracker's 60-pitch/seven-denominator caps; the tracker UI
  cells are SFX-specific).
- **Keep a dedicated SFX model/tracker in the SFX tab** (Option C still right): SFX
  must not be stored as song patterns and must not mark the song dirty.
- **Export:** one MML string per channel; pyxel MML has no multi-channel separator.
  Write files (e.g. `sfx-name/voice-0.mml`..`voice-3.mml` or a single JSON with
  `{ "voices": ["...", "..."] }`) or show/copy one string per channel in the UI;
  open decision. Note the existing `export/music.json` is the legacy compiled
  format (`CompiledSong`), not pyxel MML.
- **No custom MML parser or validator** for the asset format; use
  `Sound::set_mml` for validation and pyxel's parser for canonical checks. Custom
  parsing is only needed for grid conversion (converting pyxel MML into grid cells)
  and can either reuse pyxel's commands or a small strict subset parser.

### Why

1. **The asset contract is already defined.** `pyxel-core` 3.0.6's native MML is
   what a pyxel game can consume; emitting anything else requires the user to adapt
   it. Using `Sound::set_mml` gives exact validation and error messages with no
   duplicated grammar.
2. **Song patterns are the wrong shape.** `Pattern` requires a `PatternId`, lives
   in the song pool, carries chord spans/origin/layout and is tied to song
   undo/dirty/regeneration semantics (`song.rs:160-170`, `tracker/mod.rs`). SFX needs
   4 generic channels with no layout restrictions, no chord spans, no origin, no
   regeneration, and its own undo/dirty state that never marks the song dirty.
3. **The compiler seam is reusable for grid playback, but MML playback needs a new
   path.** For grid mode, `compile_slots` only depends on libraries plus per-slot
   rows and song defaults (`compile.rs:93-176`); extracting a neutral entry point
   taking `&Library` + defaults + rows (returning `CompiledSong`) lets grid SFX
   reuse the existing audio pipeline. For text/pass-through mode, add an MML path to
   `Audio`/`Player`/`PyxelSink` that creates a `Sound`, calls `set_mml`, and plays
   it (via `Channel::play_mml` or `play_sound`), bypassing `CompiledChannel`.
   Existing compiled music export remains untouched.
4. **Audio playback fits.** `Audio::play` accepts a one-slot `CompiledSong`
   (`audio/mod.rs:52-60`, as the tracker does at `app_state_ops.rs:73`). Add a
   `PlaybackKind::Sfx` (or equivalent) so status BPM/strip/step-view/stop-on-tab-leave
   branch cleanly, instead of forcing SFX into `Song`/`Tracker`/`Preview` arms.
5. **UI precedent exists.** Chat proves a tab can own printable input before shell
   `?`/`[`/`]` handling (`input.rs:129-135`, `chat/input.rs:102-145`). Library preview
   proves temporary compiled playback that never touches the song
   (`library/preview.rs:267-282`).
6. **Avoid `Lane`/`Layout` coupling in the SFX grid.** Generic channels (4 columns)
   avoid the song layout restrictions and the drums-lane pitched-entry restriction
   in the current tracker (`tracker/grid.rs:252-282`). Reuse `LaneNote` and
   `LaneStep` as cell primitives where they fit, or SFX-specific cell types in
   pyxel-natural units.

### Proposed shape (no code written)

- New model module (e.g. `src/sfx/`): SFX document holds either canonical pyxel MML
  text per channel (authoritative) or channels (up to 4) x steps arranged in
  16-step pages or a scrollable length (open decision); grid cells carry note,
  tone (`@` index), volume (0..127), gate (0..100), with optional channel-level
  directive blocks (`@ENV`/`@VIB`/`@GLI`, K, Y). Own undo stack and own dirty
  flag/state that does **not** mark the song dirty.
- MML module (`src/sfx/mml/` or similar): thin wrapper over pyxel's validation
  (`Sound::set_mml`) plus, for grid conversion, a converter from pyxel MML commands
  / a strict subset to grid cells and a canonical exporter from grid cells to pyxel
  MML. Typed convert errors with positions; grid->text->grid semantic round-trip
  invariant for representable content; pass-through mode keeps text byte-identical.
- Playback glue:
  - Text/pass-through: new `Audio::play_mml`-style method in `src/audio/mod.rs`,
    `Player`/`Sink` additions in `player.rs`, and `PyxelSink` implementation in
    `pyxel_backend.rs` (`Sound::new` + `set_mml` + channel `play`/`play_mml`,
    channel-level loop/start_sec, error propagation; remember to validate tone bank
    availability).
  - Grid: neutral compile entry point over `&Library`, defaults and rows; builds
    one-slot `CompiledSong`; `Audio::play(&compiled, 0, 0, start_tick, seek, looped)`,
    or reuse the same MML path if grid export -> MML -> play is desired.
- UI module (e.g. `src/ui/sfx/`): inline tab page (not overlay) with:
  - multiline MML input pane (authoritative), mode toggle pass-through vs grid-edit
    (if both are offered), Validate / Play / Stop / Export (copy or write files);
  - tracker-style 4-channel grid with the same key grammar minus song-only actions
    (no spans, regeneration, rebuild, tone-library mutation? decide), plus undo/redo;
    warn/conflict markers when text has directives not representable in the grid;
  - focus model like Chat: text focus owns all printable keys including `?`, `[`,
    `]`; grid focus edits with `Esc`/`Tab` cycling focus; `[`/`]` switch tabs only
    when grid focused and not in text input. Global Ctrl shortcuts and dialogs/help
    retain precedence as in `handle_key`.
- Paste: enable `EnableBracketedPaste` in `main.rs` setup, disable in restore, and
  handle `Event::Paste(String)` in `src/ui/session.rs`, inserting the pasted text
  (including newlines) into the focused multiline input.
- Screen/tab integration: add `Tab::Sfx` (recommend all platforms since it has no
  Chat dependency), `Screen::Sfx`, update `Tab::ALL`, `SCREENS`, `Screen::tab`,
  `input.rs` routing/`handle_page_key`, `shell::tab_rects`, mouse tab clicks, help
  topics, `README.md` Tabs section, and the count/order tests in
  `src/ui/app/tests/chat.rs:124-127`, `src/ui/shell.rs:210-217`,
  `src/ui/app/tests/input.rs`.
- Playback: add `PlaybackKind::Sfx` handling in `playback.rs` (`effective_bpm`,
  `stop_transport`, `refresh_playback_view`, step view) and stop SFX transport when
  leaving the tab like `set_tab` stops previews (`app.rs:231-247`). For text mode
  there is no compiled step view; decide whether the status line shows the MML's
  initial tempo or omits step position.
- Follow global repo rules: source files target <= 300 lines (400 ceiling), entry
  points <= 100 lines, typed errors, validate/parse at boundaries, no dead code.

### Alternatives considered

| Option | Description | Why not recommended |
|---|---|---|
| A: SFX as song pattern | Represent an SFX as a `Pattern` in the open song | Forces 5 lanes/layout rules, chord spans/origin/regeneration, song dirty/undo, `SONG_SPEEDS` default restriction, and pattern pool clutter. |
| B: Genericize the tracker overlay | Refactor `ui/tracker` to edit either a song pattern or an SFX | High coupling: `app.song` assumed across render/resolve/tone/params/spans/range and `OperationRequest`; would need many ad-hoc branches or a second model anyway. |
| C: Dedicated SFX model + tab + grid (recommended) | Separate SFX model (pyxel-natural units), MML text-first/pass-through with optional grid, neutral compiler entry or MML playback path, playback kind | More new modules, but clean ownership, smaller files, no song side effects, and reuses the proven primitives and playback seam. |

## Open decisions

| Topic | Options | Notes |
|---|---|---|
| Authority / edit mode | Text-authoritative pass-through only vs pass-through + optional grid-edit | Text-first guarantees lossless pyxel MML assets; grid is convenience. If both, define conflict/warning behavior when text contains directives the grid can't store. |
| Effects/directives in grid conversion | Reject conversion when unrepresentable vs preserve channel-level directives (`@ENV`/`@VIB`/`@GLI`, K, Y) in SFX model and re-emit on export | Reject is simpler and strict; preserving keeps real SFX editable. |
| Units in SFX model | Pyxel-natural (BPM, V 0..127, Q 0..100, `@` index, O -1..9) vs tracker units (speed, V 1..7, gate 1..16) | Pyxel-natural recommended so export needs no lossy conversion and no tracker caps leak into SFX. |
| Range policy | Inherit tracker caps (60 pitches, 7 denominators, speed 120..=432) vs full pyxel ranges | Pyxel ranges recommended for SFX; tracker caps only if reusing song `LaneNote` validation. Decide display/entry bounds for octave and length. |
| BPM model | BPM directly (recommended) vs raw speed 120..=432 | Pyxel `T` is BPM >= 1; speed truncates and caps range. |
| Tone-bank mapping | `@0`..`@3` built-ins only vs runtime-configured tone bank / app tones | Pyxel `@n` indexes the runtime bank; app `ToneId` is a different concept. Decide whether SFX grid exposes built-ins or a tone-bank editor/bridge, and how playback ensures the bank is populated. |
| Export packaging | One `.mml` file per channel vs JSON `{voices:[...]}` vs copy-to-clipboard one channel at a time | Pyxel MML has no multi-channel separator. No clipboard crate today. Decide file naming/location and whether to reuse the Export tab or keep SFX export in the SFX tab. Existing `export/music.json` stays the legacy compiled format. |
| Grid length model | Fixed 16-step pages concatenated vs scrollable variable-length grid | Pages fit existing grid/compiler assumptions; scrollable handles long strings better. |
| Non-grid durations | Reject vs quantize to chosen step grid | Reject is predictable; quantize is friendlier but lossy. |
| Validation ownership | Always `Sound::set_mml` vs strict subset validator for grid mode | `Sound::set_mml` is canonical for text; grid mode can add representability checks without duplicating pyxel grammar. |
| Persistence | Scratchpad in memory, file (e.g. `.mml`/`.sfx`), attached to song | Avoid marking song dirty; scratchpad simplest. |
| Transport loop | Always loop vs play once (or toggle) | Tracker loops; SFX stings often play once. `Channel::play_mml` takes `should_loop`. |
| `[`/`]` tab switching while editing | Only when grid focused (recommended) vs always | Text input needs `[` `]` characters; Chat precedent is focus-dependent. |

## Sources

- Pyxel native MML docs (pinned checkout):
  `C:\Users\dana_\.cargo\git\checkouts\pyxel-6764657844044efe\66c3a9f\docs\mml-commands.md`
  (online: <https://kitao.dev/pyxel/mml-studio/mml-commands.html>)
- Pyxel-core 3.0.6 (rev `66c3a9f48fa9038f9bde0278f0b44f28bd9af47b`, `Cargo.lock:1929-1932`):
  `crates/pyxel-core/src/mml_parser.rs`, `sound.rs`, `channel.rs`, `tone.rs`;
  docs decision `docs/design/design-decisions/public-contract-python.md` (old MML
  removed in 3.0).
- Generic MML background (third-party dialects, not pyxel):
  - <https://mml-guide.readthedocs.io/basics>
  - <https://mml-guide.readthedocs.io/structure>
  - <https://github.com/superctr/ctrmml/blob/master/mml_ref.md>
