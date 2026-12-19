# 01: Rename Songs tab to Files (prefactor)

**What to build:** The top-level Songs tab becomes the Files tab across both user-facing text and the shared code identity. The tab label reads `Files`, the page heading reads `Files in this folder`, and the help topic is titled `Files`. The shared file-manager identity (tab/screen, module, row, command, list id, selection and scroll state) is renamed to Files/file-manager names, while song-specific operations keep their song names. Behavior is otherwise unchanged: tab order, bracket cycling, SFX entry by switching to the SFX tab, and all existing song file actions work exactly as before.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Tab label reads `Files`, page heading reads `Files in this folder`, and the help topic title and help-topic test names read `Files`.
- [ ] Shared file-manager identity is renamed to Files names everywhere (no stale Songs naming on the shared tab/module/row/command/list-id/state types); song-specific operations keep song names.
- [ ] README and any in-app text that names the Songs tab now say Files.
- [ ] All existing app UI tests pass with updated names/labels; no behavior change (tab cycling, SFX entry by tab, song/file actions, help-topic order all unchanged).
- [ ] Formatter is clean and the affected tests are green.
