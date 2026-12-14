# 02: Reserved audition channel in the audio layer

**What to build:** The structural channel split at the audio layer, end to end: the backend init pushes a fifth pyxel channel onto the global pool and the sink holds it in a dedicated field as its exclusive audition channel; transport operations keep channels 0–3; preview operations route through dedicated trait methods that never accept a transport channel index; audition failures become audition-scoped; the recording fake mirrors the new contract. After this ticket the app behaves exactly as before user-visibly (guards still refuse auditions during playback) — the layer lands first so the user-facing switch-on is a small, separate change.

**Blocked by:** 01 (the spike must have passed; its verdict gates the mechanism)

**Status:** resolved

- [x] Backend init pushes one extra pyxel channel onto the global pool; the sink holds it in a dedicated field (the audition channel); the push happens before the sink clones its transport channel handles
- [x] The transport play path sets sounds only on channels 0–3; transport stop stops only 0–3; the playhead position read stays channel-0-based
- [x] Preview note/instrument/stop route through new dedicated sink-trait methods that never accept a transport channel index, so preview code is structurally unable to address transport channels
- [x] An audition failure (set/play error on the audition channel) disables further auditions for the session only; the transport's channels and playhead are untouched (the shared transport-failure path still stops everything when the transport itself fails)
- [x] Stopping a preview stops the audition channel unconditionally; the previous defensive guard (skip the stop while a transport playhead exists) is deleted — the channel separation replaces it
- [x] A transport starting or stopping never cuts a sounding audition; an audition never cuts the transport — in either direction, on both the success and error paths
- [x] The silent fallback backend's auditions remain no-ops and its clock-driven playhead is untouched
- [x] The recording test double records `StopPreview` unconditionally (replacing the suppress-while-playing behavior); `Note`/`Instrument` remain the audition-request variants; no channel field is added to the fake
- [x] Existing transport tests (play/stop/range, playhead) pass unchanged — the transport path is untouched by this ticket
- [x] Quality gate clean: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (repo standard: vcvars64 shell because pyxel builds SDL2)

## Comments

Resolved by Ticket02AudioLayer (commits fc9e9b9 + d4a9d65 on top of spike 9138376). User-visible behavior unchanged: the audition guards stay; ticket 03 switches them on.

- `PyxelSink::new` pushes `Channel::new()` onto `pyxel::channels()` and holds the pushed channel in a dedicated `audition` field, before cloning the four transport handles; transport play/stop stay bounded to channels 0–3 and `position()` stays channel-0-based.
- `Sink` gains `play_preview`/`stop_preview` (no transport index); `Player::preview` routes only through them, and `Player::stop_preview` is unconditional — the 23eb591 playhead guard is deleted. Audition set/play errors set a session-scoped `audition_failed` flag and stop only the audition channel (transport playhead/channels untouched); the transport `fail()` path still stops channels 0–3 plus the audition channel.
- `RecordingAudio::stop_preview` records `StopPreview` unconditionally; no channel field added. The mouse-release regression test now asserts only "no transport `Stop`" (its full rewrite to "exactly one `StopPreview`" is ticket 03, per plan). The unused `test_support::cell` helper was deleted — it failed `clippy -D warnings` dead-code on the touched file.
- New tests pin the split at the sink seam (`src/audio/player/tests.rs`: preview plays only via the preview path, transport toggle never cuts a sounding audition, audition set/play failures leave the playhead intact and disable further auditions, unconditional `stop_preview`, transport failure stops everything) and at the fake seam (`src/ui/test_support.rs`: audition requests recorded during fake playback with no transport calls, unconditional `StopPreview`). Silent fallback untouched and still covered.
- Quality gate (vcvars64 shell): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` all clean — 364 lib tests passed (1 ignored pyxel init), 2 end-to-end passed.
- Code review (skill://code-review, fixed point 9138376): Standards — no blockers/majors; minors fixed in d4a9d65 (clone pushed channel instead of pool-index assumption; stale trait doc), two minors left by design (regression-test exactly-one pin is ticket 03's rewrite; audition error text is not retained because the spec scopes the failure to disabling auditions with no status surface — main-spec line 409 amendment is ticket 03's). Spec — verdict correct; all ten checkboxes implemented; sole scope note was the `cell()` deletion above, required for the gate.
