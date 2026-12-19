# 07: Remove in-SFX Ctrl+O picker; help and README sweep

**What to build:** The in-SFX file picker overlay is removed entirely: its state, rendering, key handling, help entries, and picker-only tests are deleted, and `Ctrl+O` becomes unbound — it never opens a picker on the SFX tab or the Files tab and behaves like any other unbound key on the active surface. SFX-tab rename-active (`F2`) and close (`Ctrl+W`) remain. Everything the picker did (open/switch with dirty guards, rename, delete, refresh) is available through Files row actions with the same underlying rules. Help topics (Files, Global, SFX) and the README document the Files table with its kind column, the `n`/`N`/Enter/F2/Del/F5 keys, greyed tabs and why they are blocked, neutral/Text/Grid focus, SFX entry and switching through Files, the enabled set during SFX, and that `Ctrl+O` is gone; hint rows follow the active tab and focus.

**Blocked by:** 05: Open and switch documents from Files with guards and load-before-commit; 06: Manage both file kinds from Files: rename, delete, refresh, selection

**Status:** ready-for-agent

- [ ] Picker overlay state, rendering, key handling, `Ctrl+O` binding, help entries, and picker-only tests are deleted; no picker opens on any key in SFX or Files mode.
- [ ] `Ctrl+O` behaves like an unbound key on both enabled tabs (no picker, no state change beyond standard unbound-key handling).
- [ ] SFX-tab `F2` rename-active and `Ctrl+W` close still work; all picker behaviors remain reachable via Files row actions.
- [ ] Help topics (Files, Global, SFX) and README describe: the Files table with kind column and `-` placeholders, the `n`/`N`/Enter/F2/Del/F5 keys, greyed tabs and their status messages, the neutral → Text → Grid focus ring (including `?`/`[`/`]` ownership and paste rules), SFX entry/switching through Files, and the enabled set during SFX; hint rows follow the active tab and focus.
- [ ] Help-topic tests cover the updated Files/Global/SFX content; existing tests that referenced the picker or `Ctrl+O` are removed or updated; formatter clean and affected tests green.
