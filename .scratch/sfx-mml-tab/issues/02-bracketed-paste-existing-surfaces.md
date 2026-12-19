# 02: Bracketed paste routing for existing text surfaces

**What to build:** Enable terminal bracketed paste and route `Event::Paste` through the existing insertion and filtering rules of every focused editable text surface, with regression coverage for existing surfaces, so SFX multiline paste later does not regress Chat, dialogs, or Library pasting.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Terminal session setup enables bracketed paste at start and disables/restores it on normal exit, initialization errors, and panic/cleanup paths.
- [ ] `Event::Paste` inserts into the focused editable surface using that surface's existing character filtering, length, and validation rules: Chat input/session box, text prompt dialogs (Save As, rename, library names, etc.), and Library text editors; numeric prompts filter or reject non-digits per existing validation.
- [ ] Paste into non-text or unfocused surfaces, or overlays that do not own text input, leaves behavior unchanged.
- [ ] Existing key-event insertion behavior is unchanged; existing music/chat tests stay green apart from required help/tab-registry updates later.
- [ ] Test support exposes a paste-event helper, and regression tests prove pasting into Chat input and a name dialog inserts correctly.
