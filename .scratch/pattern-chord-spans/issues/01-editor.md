# 01: Chord-span editor in the tracker

**What to build:** Pressing `Ctrl+K` in the tracker opens a popup for the pattern the tracker is showing. It lists the pattern's chord spans (step plus resolved root) and lets the composer write, replace and delete spans from a library progression and entry, with a pinned focus/scroll model, a one-snapshot undo session, and statuses naming the blast radius. Edits touch only the stored span snapshot: current steps, playback and export are untouched. Opening is refused during playback, and any external undo/redo while the popup is open closes it without mutation. A complete session — open, choose source, write, delete, undo — works end to end through synthetic tracker key events.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] `Ctrl+K` on the tracker opens the editor for the current pattern and is inert on every other page; the popup takes key precedence as specified (dialogs, Pattern Info, help, generator overlay, tone editor and params popup first).
- [ ] The popup lists every span's step and resolved root, marks the first row focused and highlighted, and scrolls the focused row into view; with a short terminal the popup is capped to the tracker content area and the span list viewport is the remaining rows after the three source fields and one footer line.
- [ ] A pattern with no spans shows the exact non-focusable row `no spans` with the `chord` field focused; the raw 12-digit mask never appears in the popup.
- [ ] Opening while the transport runs is refused with a status; the transport keeps running; spans, dirty flag and undo length are unchanged.
- [ ] `Esc` and `Tab` close the popup without mutating anything.
- [ ] The chord source defaults on every open to the pattern origin's progression, else the song generator's progression for a pattern with no origin; no source choice is remembered. The step initialises from the tracker cursor, with a cursor on the pad row starting at step 15, and wraps 0–15 under `Left`/`Right` (15 → 0 and 0 → 15).
- [ ] `chord` cycles every library progression in library order showing id and name; `entry` cycles that progression's entries, stored 0-based and displayed 1-based, clamped to the last entry when cycling to a shorter progression; the field shows the entry's `bar.step` location (1-based bar, 0-based step) and the resolved root.
- [ ] A `repeat` entry writes its target's mask and base; a non-repeat entry writes its own mask and explicit base, and writes no base when it has none.
- [ ] `Ins` and `Enter` write at the chosen step and silently replace an existing span there; spans stay ascending and unique; a write whose mask and base already match that step is a complete no-op (spans, dirty flag, undo length, status, highlight and focus unchanged).
- [ ] With empty spans, a write at step 0 creates the first span; a write above step 0 creates only the step-0 span from the chosen source, so a second write is needed for the mid-bar span; the bootstrap status names the step actually written (`span 0 added`).
- [ ] `Del` removes the highlighted span from any focus. Deleting step 0 while other spans exist is refused with the `cannot delete the step-0 span` status, pushes no undo and does not dirty the song. Deleting the sole span returns to `no spans` with focus on `chord`. After a mid-bar delete, focus and highlight clamp to `min(old index, len - 1)`; a delete while a field is focused leaves focus on that field; `Del` on an empty list is a no-op.
- [ ] The first successful mutation in a session pushes one undo snapshot and later mutations join it; reopening starts a fresh session; no-op opens and refusals push nothing. `Ctrl+Z` reverts the whole session and `Ctrl+Y` reapplies it.
- [ ] Any external `Ctrl+Z`/`Ctrl+Y` while the popup is open closes it without mutation before the restore applies; a restore that removes or clamps away the editor's pattern (including one that empties the pool) leaves it closed; reopening starts a fresh session.
- [ ] Every successful mutation marks the song edited and then sets a status naming the actual step written or deleted and the pattern's arrangement use count; the status survives the dirty mark.
- [ ] The footer hint line renders exactly `Ins write  Del delete  Esc close · spans affect Regenerate/Rebuild only`.
- [ ] A span write leaves the pattern's steps and the compiled export unchanged, does not auto-regenerate, and does not alter playback or export; `Ctrl+R` and `Ctrl+B` still read the stored non-empty spans.
- [ ] The behavior is covered by the spec's editor/popup/focus test branches through the existing app-shell tracker key seam, in the new editor test module; the quality gate passes.
