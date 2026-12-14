# Audition during playback

Status: ready-for-agent

## Problem Statement

A composer is listening to a song or pattern loop and hears a spot where they want to
try a different tone or check a key. They click a piano-strip key, or press `Space` in
the tone editor — and nothing sounds. Every audition surface in the app is refused
while any playback runs, so hearing a note always means stopping the music first. The
refusal also silences the `<<`/`>>` octave arrows mid-playback, even though shifting
the octave touches no audio at all. To the composer this feels arbitrary: the machine
has four playing voices, the note is one click away, and the app refuses to make it.

## Solution

Give auditions their own audio channel — a fifth pyxel channel reserved for previews —
so a key click, a tone-editor preview or an octave shift can happen while the song
transport or pattern loop keeps playing, completely untouched. The transport keeps its
four channels; the fifth belongs to audition alone. Clicking a key during playback
plays the note on top of the music; releasing the mouse cuts the audition; the
playhead, the step view and the music never stutter or lose a voice.

## User Stories

1. As a composer, I want to click a piano-strip key while the song transport is
   playing, so that I can hear a note without stopping the music.
2. As a composer, I want to click a piano-strip key while the tracker pattern loop is
   playing, so that I can audition against the groove I am editing.
3. As a composer, I want to click `<<`/`>>` while any playback is running, so that I
   can reach another octave to audition into without stopping the transport.
4. As a composer, I want `Alt+Left`/`Alt+Right` to shift the input octave during
   playback, so that keyboard and mouse routes behave the same.
5. As a composer, I want the octave arrows to stop being dimmed during playback, so
   that the strip does not advertise a refusal that no longer exists.
6. As a composer, I want the octave shift refused inside a tracker range selection
   (a new check this feature adds), so that a shift can never desynchronize the
   range's note-entry anchor.
7. As a composer, I want the audition's tone precedence (selected tone, selected
   instrument, tracker lane tone, pool pattern tone, fallback) to be identical
   whether or not playback runs, so that auditioning means the same thing in both
   states.
8. As a composer, I want a mouse release to cut the sounding audition on its own
   channel, so that held keys do not ring on after I let go.
9. As a composer, I want a transport starting or stopping while an audition is
   sounding to leave the audition alone, so that the transport never cuts a preview
   and a preview never cuts the transport — in either direction.
10. As a composer, I want the transport's four voices to be structurally unreachable
    by audition code, so that no future input path can mute a playing voice again.
11. As a composer, I want the playhead to stay truthful while I audition, so that the
    step view, arrangement cursor and tracker play row keep following the music.
12. As a composer, I want to audition in the tone editor (`Space` / `Preview` button,
    and wave/ADSR change re-auditions) while playback runs, so that I can design a
    tone against the mix it will sit in.
13. As a composer, I want each audition to be a one-note preview on the reserved
    channel with the source's audition sound (volume 7, no gate, single note), so
    that auditions sound exactly as they do today when nothing is playing.
14. As a composer, I want the silent-audio fallback (no pyxel) to keep working, so
    that audition-on-its-own-channel changes nothing when audio is unavailable.
15. As a developer, I want the fifth channel created at backend init and kept for the
    sink's lifetime, so that every audition targets the same reserved voice.
16. As a developer, I want the transport's play/stop loops bounded to channels 0–3,
    so that the reserved channel is structurally outside transport code.
17. As a developer, I want an empirical spike before implementation, so that the
    runtime-channel-push design is proven by running it, not only by reading.
18. As a composer, I want tracker note and drum entry to stay refused during
    playback, so that entry semantics (write + advance + audition) never mutate the
    pattern under a running loop.
19. As a composer, I want library `P` previews (drums/bass/rhythms) to keep replacing
    running playback, so that the preview feature's existing transport contract is
    unchanged.
20. As a composer, I want the recorded audio fake to mirror the real channel split,
    so that tests can pin "audition on its own channel, transport untouched" without
    a live audio device.
21. As a composer, I want to audition an instrument on the Library Instruments page
    (`Space`, and wave/note/ADSR field re-auditions) while playback runs, so that I
    can design an instrument against the mix it will sit in.

## Implementation Decisions

- **Reserved preview channel via runtime push.** The audio backend init pushes one
  additional pyxel channel onto the global channel pool (`pyxel::channels()` is a
  `Vec<RcChannel>` behind a `DerefMut` guard; the mixer resizes its per-render mix
  state to `channels().len()` on every callback in the pinned pyxel rev). The sink
  holds that channel in a dedicated field as its exclusive audition channel — it
  lands at index 4 at runtime, but the decision is the dedicated field (with
  dedicated preview methods, below), not raw index passing through preview code.
  The transport's channels stay 0–3. Rationale: gives the exact same behavior as
  bumping pyxel's `NUM_CHANNELS` compile-time constant without forking or vendoring
  pyxel. The pinned-rev dependency (`Cargo.toml` pins the git rev) makes the relied-on
  mixing behavior stable against upstream drift; a dep bump re-verifies it through the
  audio suite before shipping.
- **Spike gate.** Before feature code, the implementing agent runs an empirical check
  on the real backend: push the fifth channel, run a transport loop, play a note on
  the audition channel, and confirm both run concurrently with independent
  `play_position` values. The spike requires a machine with a working audio
  output device, because pyxel's mixer callback (and thus `play_position`
  advancement) only runs after SDL audio init succeeds. If the check fails, stop
  and report — the fork path
  (`NUM_CHANNELS = 5`, vendored pyxel) is the fallback and is a new decision, not one
  chosen silently.
- **Sink/trait shape.** The pyxel sink gains a dedicated audition channel — a fifth
  `RcChannel` pushed onto the global channel pool at backend init and held by the
  sink as its own field. The transport `play`/`stop`/position paths keep their
  channel indices 0–3. The preview path uses new dedicated trait methods
  (`play_preview`, `stop_preview` — names may adapt to the codebase's actual trait
  vocabulary) that never accept a transport channel index, so preview code is
  structurally unable to address transport channels; the outer
  `preview_note`/`preview_instrument`/`stop_preview` operations route only through
  them. The position read stays channel-0-based, so an audition can never perturb
  the playhead. The silent fallback backend's auditions remain no-ops and its
  clock-driven playhead is untouched.
- **Audition-scoped failure.** An audition failure (a set/play error on the audition
  channel) disables further auditions for the session and leaves the transport's
  channels and playhead untouched, unlike the shared transport failure path, which
  stops everything — so story 9's either-direction invariant holds on the error
  path too.
- **Unconditional release semantics.** `stop_preview` stops the audition channel
  unconditionally: it can no longer harm the transport because the channels are
  disjoint. The previous defensive guard (skip the stop while a transport playhead
  exists) is deleted — the structural separation replaces it. A transport starting or
  stopping never cuts a sounding audition; an audition sounding through a transport
  toggle is bounded by the single note's length.
- **Guard removals.** The playback refusal is removed from: the shell audition
  operation (piano-strip key clicks), the tone-editor audition/re-audition paths
  (tracker and Library Tones), the Library Instruments-page audition (`Space` and
  wave/note/ADSR field re-auditions — main-spec line 553 is amended, see Further
  Notes), and the input-octave shift (both `<<`/`>>` clicks and
  `Alt+Left`/`Alt+Right`). The octave shift keeps every other rule: clamp to
  `0..=4`, persistence, no tracker cursor movement. It also gains a new refusal
  inside a tracker range selection — `shift_octave` (or the shell `Alt` handler)
  checks the tracker range anchor, a check this feature adds rather than one
  already present; main-spec line 451's range half stays.
- **Guards kept.** Tracker note and drum entry keep the playback refusal (entry is a
  write+advance+audition composite; its write half must not mutate a pattern under a
  running loop). Library drums/bass/rhythm grid entry keeps the playback refusal
  (write+advance entry — the drums hex path also auditions — must not mutate a
  library pattern under a running loop; main-spec lines 539/541 unchanged), same
  composite-write rationale as tracker entry. Library `P` previews keep replacing
  running playback (they are transports, not auditions).
- **Strip visuals.** The octave arrows are no longer dimmed during playback — the dim
  state still reflects "the shift would clamp at the end", which is its only remaining
  meaning.
- **Recorded test double.** The recording audio fake distinguishes transport calls
  from audition calls by request kind (`Play`/`Stop` vs `Note`/`Instrument`/
  `StopPreview`), with no channel field — tests pin the request separation, not
  channel bookkeeping, and need no live device.

## Testing Decisions

- Tests assert observable behavior through public seams only: which requests the
  audio seam received, what state the app holds after input, and what a rendered frame
  shows. No test pins internal channel bookkeeping or glyph coordinates.
- **Existing seams used, no new ones:**
  - *Seam 3, shell input* (`src/ui/app/tests/input.rs`): the existing refusal test
    (`audition_and_octave_shifts_are_refused_during_playback`) is replaced by its new
    contract — key click and `Alt+Right` during a fake-running transport emit an
    audition request and change the octave; the transport's recorded calls are
    untouched by the click. Prior art: the same file's click-audition tests and the
    octave-clamp tests.
  - *Seam 5, fake audio backend* (`src/ui/test_support.rs`): `StopPreview` is
    recorded unconditionally, replacing the current suppress-while-playing
    behavior; `Note`/`Instrument` stay the audition-request variants and no
    channel field is added to the fake (tests must not pin channel bookkeeping).
    During playback, `Note`/`Instrument` requests still reach the fake while the
    recorded transport calls are untouched by the audition. Prior art: the `Call`
    log variants.
  - *Mouse-driven transport test* (`src/ui/app/tests/tracker_transport.rs`, the
    yesterday-fix regression test): updated to pin the structural invariant — a
    mouse release on an octave arrow during playback emits exactly one
    `StopPreview` and no transport `Stop`, and leaves the transport running. The
    test's name and setup stay.
  - *Transport seam* (`src/ui/app/tests/song.rs`, tracker_transport.rs): existing
    play/stop/range tests keep passing unchanged — the transport path is untouched.
- **Quality gate** (repo standard, run from a `vcvars64` shell because pyxel builds
  SDL2): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` — all clean before the work is done.

## Out of Scope

- Auditions during a tracker **range selection** (entry refusals unchanged; the
  octave shift inside a range selection is refused — by the new check in Guard
  removals, not by any existing one).
- Tracker note/drum **entry** during playback (write+advance semantics stay
  stopped-state actions).
- Library `P` previews (drums/bass/rhythms) — they already own a one-bar transport
  and keep their replace-running-playback contract. Enabling library
  drums/bass/rhythm grid entry during playback is likewise out of scope (its
  refusal stands, Guards kept); only the Instruments-page audition is enabled.
- Enabling more than one simultaneous audition voice, polyphonic previewing, or a
  dedicated audition mixer volume/pan — one note at a time is the contract.
- Forking or vendoring pyxel, or changing its compile-time channel count — the
  runtime push is the chosen mechanism; the fork exists only as a stop-and-report
  fallback.
- Any change to audition tone precedence, audition sound parameters, or the piano
  strip's visual layout beyond the arrows' dim state.

## Further Notes

- The mechanism rests on one empirical behavior of the pinned pyxel commit: the mixer
  sizes its per-render mix state from `channels().len()` on every callback, so a
  runtime-pushed channel is mixed without any other change. Verified by reading the
  pinned source (global channel pool is a `Vec<RcChannel>` behind a mutable guard; the
  const is only the initial sizing). The spike converts that from "verified by
  reading" to "verified by running".
- Four extra mixed voices of headroom concern do not apply here — the change adds one
  voice (5 vs 4), software-mixed; inaudible unless a song maxes all four lanes at full
  volume.
- This feature supersedes part of the channel-0 mouse-up fix (unconditional
  `stop_preview` on release). The fix's invariant ("a release never stops the
  transport") is kept and becomes structural rather than defensive; its regression
  test is updated, not deleted.
- When the implementation lands, the main spec's rule lines are amended in the same
  change: story 78, the "Audition is refused during any active playback" paragraph,
  the tone-editor "refused during playback" clause, seam 3's refusal assertion, the
  drums-grid reducer's "does not audition" clause, line 409 (a failure disables
  playback and audition — the transport half stands and the audition half becomes
  audition-scoped), line 451 (the Interaction paragraph: `Alt+Left/Right` ignored
  while playing or in a range selection — the amended text keeps only the
  range-selection refusal, the new check above), line 553 (Instruments fields:
  `Space` auditions the instrument, refused while playback runs — becomes
  enabled), and line 631 (Seam 5: "proves no request during playback" — rewritten
  to prove audition requests do reach the fake during playback while transport
  calls are untouched).
