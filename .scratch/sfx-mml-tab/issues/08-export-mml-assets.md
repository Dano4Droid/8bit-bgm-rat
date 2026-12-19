# 08: Export MML assets

**What to build:** Per-voice Pyxel MML asset export from the SFX tab with validation, silent-document refusal, name handling, atomic file writes, and stale voice cleanup.

**Blocked by:** 05

**Status:** ready-for-agent

- [ ] Export action/shortcut (`Ctrl+E`) validates all voices with Pyxel's parser first; invalid MML surfaces Pyxel errors and writes nothing.
- [ ] Next, if no voice contains any Note command (empty, rest-only, or state-only), export refuses with `nothing to export` before prompting for an untitled name; only when at least one note exists does an untitled SFX prompt Save/Save As first, and cancel/failure writes nothing.
- [ ] Export creates `export/sfx/<name>/` as needed and atomically writes each non-empty voice string to `voice-<index>.mml` using 0-based voice indices, UTF-8 plain text (empty voices skipped; state-only/rest-only non-empty voices written when active predicate passes).
- [ ] After successful writes, stale `voice-<n>.mml` files in that SFX's export folder that are not part of current output are removed; unrelated files remain untouched.
- [ ] Status reports written paths/errors; existing `export/music.json` behavior is untouched.
- [ ] Tests cover service validation/order/no-Note/empty/name/cleanup and App shell export actions and messages.
