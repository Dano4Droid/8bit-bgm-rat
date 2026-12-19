# 09: SFX help, documentation, and final visual polish

**What to build:** Complete user-facing documentation and final SFX tab chrome/hint polish, with help tests updated and a real TUI visual verification of the finished SFX workflow.

**Blocked by:** 07, 08

**Status:** ready-for-agent

- [ ] In-app SFX help topic documents workflow and keys: Ctrl+S, Ctrl+Shift+S, Ctrl+N, Ctrl+O, Ctrl+Z/Y, Ctrl+Q, F2, F5, F6, F7, F8, Ctrl+1..4, Ctrl+T, Ctrl+G, Ctrl+B, Ctrl+E, Ctrl+W, Tab focus toggle, Enter behavior by cell, `?` precedence, bracket behavior in SFX mode, picker keys, and mode lock/return behavior.
- [ ] Global/help topics and existing help tests are updated to reflect SFX tab presence and SFX keys/messages; no advertised shortcut contradicts implementation.
- [ ] README documents the SFX tab: saved `.bgmrat-sfx` format, Pyxel MML validation (including lowercase acceptance), conversion/cell/command/tempo rules, grid-synced vs stale/text playback/loop/padding, audition/strip, export paths, undo/dirty, single-document mode switching, and disabled music/API behavior.
- [ ] SFX-specific hint row and status-line wording match implemented keys and observable messages; final layout polish reviewed for header, text pane, multichannel grid, command overlay, picker, strip, hints, and disabled-tab messaging.
- [ ] Existing music tests remain green; formatter and covering checks are clean.
- [ ] One real TUI/PTY pass at common terminal sizes verifies layout, scrolling, focus, paste, playhead highlight, mode-lock messaging, and no truncation/overlap; real audio smoke is performed if available (never live network).
