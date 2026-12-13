# 06: Audio

**What to build:** The audio trait's real implementation over headless-initialized pyxel: compile/play/stop/position, the current step view (compiled per-step tick offsets, never `speed * bar`), play-range slicing with `slice_start_tick` and `seek_tick` carried separately, and a silent fallback (`audio unavailable`) when init fails or panics — editing and export keep working. `RcSound`/`RcChannel` handled as `Arc<Mutex<...>>`, poison-safe, no global sound bank. No fifth channel for preview; no MIDI anywhere.

**Blocked by:** 02, 04.

**Status:** done

- [x] Headless init works in CI without an audio device; failure or panic is caught at startup and sets `audio unavailable` without blocking launch
- [x] A step override changes the compiled tick offset and playhead time (seam 12)
- [x] Play range: slot-range play passes `0, 0`; the tracker's slice starts at `<<` and seeks to the cursor; the loop restarts at the slice start (seam 13)
- [x] A layout override that disables a previously active lane silences it; a channel remap does not inherit the other lane's tone/volume/note state (seam 12)
- [x] With `audio unavailable`, playback and audition requests become silent no-ops while state still advances
- [x] Quality gate passes
