# 03: Single-document SFX mode with text-only MML editor

**What to build:** A UI-independent SFX service and saved `.bgmrat-sfx` documents plus an editor-first SFX tab for Pyxel MML text, implementing the single-active-document mode: entering SFX guards and drops the song, music functions and song API are disabled, and closing SFX returns to a fresh unsaved song. Grid conversion, playback, export, and undo/redo arrive in later tickets.

**Blocked by:** 01, 02

**Status:** ready-for-agent

- [ ] SFX domain/service module owns document model (1–4 canonical Pyxel MML voice strings), Pyxel validation via `Sound::set_mml` per voice, storage/list/open/save/save-as/close operations, and exposes a UI-independent seam for the later AI API; it imports no music model, compiler/tracker/generator, or music UI operations.
- [ ] Saved SFX files are plain UTF-8 JSON `sfx/<name>.bgmrat-sfx` with `format` = `8bit-bgm-rat-sfx`, `version` = `1`, and `voices` array 1–4; unknown extra top-level fields are ignored; wrong format/version, missing/wrong types, bad voice count, or invalid Pyxel MML fail load cleanly without mutating state.
- [ ] Saves validate all voices and write atomically via temp+rename; SFX name validation uses neutral helper with SFX wording.
- [ ] New untitled SFX starts clean with one empty voice; Open picker lists `sfx/*.bgmrat-sfx` and opens a selected file; Save/Save As/Close work; New/Open/Close/quit guard a dirty SFX with Save/Discard/Cancel and Cancel leaves state unchanged.
- [ ] The SFX tab is editor-first (placed after Export, before Chat where present) with a header showing name/untitled, dirty marker, selected voice, and validation state; the multiline MML text pane edits/pastes the selected voice (using ticket 02 paste helper) and displays Pyxel validation errors with position/message; invalid drafts stay in memory but Save/Save As/Close refuse.
- [ ] Voices support 1–4: `Ctrl+1..4` selects an existing voice, `F7` appends an empty voice and selects it, `F8` removes the selected voice when more than one (nearest remaining selected), undo not yet required; selected voice text is shown and grid/command concepts are not yet rendered.
- [ ] Entering SFX from music runs the quit-style Save/Discard/Cancel guard on a dirty song, drops the song and all song-scoped runtime state (music undo, derived caches, tracker/generator/library selection, chat/song binding and runner, pending music transport), and opens the new untitled SFX editor; Cancel stays in music; a clean song switches without prompt.
- [ ] While SFX is active, every other tab (Songs, Configs, Song, Library, Export, Chat), music transport/shortcuts, template/song file operations are blocked with a visible `Close SFX to return to music` message; only SFX content, global shell/help/dialogs/strip, and quitting remain available.
- [ ] Existing HTTP song/app operations (song new/open/save/get, playback get/stop, input octave, batch) are rejected uniformly while SFX is active with HTTP 404 envelope `{ok:false,error:{code:"not_found",message:"not found: no song active (SFX mode)"}}`; a rejected batch returns that single envelope with no entries executed; no state mutates; static reference reads may still serve schema.
- [ ] Closing SFX (dirty-guarded) drops it from memory and returns to startup-style music state: fresh unsaved song on the Song tab, fresh music UI/chat state, existing Songs show/open behavior intact; quitting from SFX guards SFX then exits (does not return to music).
- [ ] Contextual shortcuts on SFX tab (`Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N`, `Ctrl+Q`) act on the active SFX; `Tab`/focus and `?` help precedence follow the spec; new/open reset SFX loop/entry state placeholders for later features.
- [ ] Tests cover SFX service/storage and App shell seams using temporary directories and recording audio; existing music tests change only for tab registry/help expectations required by the new SFX tab.
