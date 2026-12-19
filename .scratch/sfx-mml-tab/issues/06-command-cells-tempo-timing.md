# 06: Command cells, tempo editor, and timing plan

**What to build:** Editable per-voice command cells (free-text Pyxel state commands), shared/effective tempo display and editing, eventless/T-only rules, and the exact row↔seconds timing plan that playback will consume.

**Blocked by:** 05

**Status:** ready-for-agent

- [ ] Command cells open a single-line overlay editor on Enter showing the full snippet with wrapping/scrolling and validation errors; Enter commits valid text, Esc cancels and restores previous; invalid commits reject with previous value restored; bracketed paste inserts text into the overlay.
- [ ] Command snippets accept free-text Pyxel state commands (`@`, `V`, `Q`, `O`, `<`, `>`, `K`, `Y`, `@ENV`/`@VIB`/`@GLI` selects and brace definitions), reject notes/rests/repeats/`L`, validate via the strict parser/Pyxel rules, and emit verbatim at the row start before that row's note/rest.
- [ ] Command ordering semantics are implemented and tested: in silence commands split rests as needed; on a Hold row while a note sounds they re-articulate the same pitch from that row with the new state; converted source MML never creates such splits; commands after the final event/eventless voices use the editable virtual voice-end tail cell and re-emit zero-duration in order.
- [ ] Effective start tempo for a content voice is the last `T` before its first Note/Rest event (or last `T` anywhere in an eventless content voice), default 120; empty voices are ignored; header shows shared tempo when content voices agree, `mixed` when they disagree, `-` when invalid; empty voices never cause `mixed`.
- [ ] Status-line BPM shows effective tempo at cursor/playback row when grid-synced, otherwise shared start/`mixed`/`-`; empty/state-only/T-only voices and Add Voice on a non-120 tempo behave consistently and do not create a false `mixed`.
- [ ] Tempo editor (`Ctrl+B` or header click) opens a numeric popup (integer >= 1), requires valid Pyxel texts, normalizes each content voice to one leading `T<bpm>` by removing all leading `T` (all `T` in eventless voice), leaves post-event commands untouched, and is one undoable edit showing `BPM <n>`; on all-empty SFX it writes `T<bpm>` into the first voice while leaving others empty; grid-synced edits update grid/timing, stale edits rewrite texts and keep grid stale.
- [ ] Single-voice `T` in row 0 command cell normalizes to shared start tempo (no duplication); rows > 0 store `T` in row command cells and drive the timing plan from that row; multi-voice row command cells reject `T`; conversion refuses differing content-voice effective start tempos or any post-event `T`.
- [ ] Regeneration lifts leading `T` into shared start tempo and emits one leading `T<bpm>` at the start of every output voice; T-only voice becomes empty when another voice outputs; when no voice outputs, first voice emits `T<bpm>` carrier; no duplicate `T` in tails/row cells; T-only/all-empty tempo persists through save/reload/regenerate/Add Voice.
- [ ] Timing plan computes exact row start/end seconds using Pyxel's tempo-to-clocks-per-tick conversion and tick arithmetic, piecewise for single-voice mid-stream `T` rows, and supplies cursor seek row→seconds and playhead seconds→row lookups; stale mode derives status tempo transiently from valid texts.
- [ ] Undo/redo covers command commits, tail edits, and tempo edits; status/header/hints updated; tests cover service rules and App shell interactions (including eventless, T-only, mixed, invalid drafts, undo).
