# 03: SFX neutral entry focus ring (bracket, help, and paste ownership)

**What to build:** The SFX tab's keyboard focus becomes a three-state ring: Neutral → Text → Grid → Neutral. `Tab` advances and `Shift+Tab` reverses. Every SFX mode entry (from music via New SFX or opening a saved SFX), every New SFX, and every open/switch of an SFX document starts in Neutral; switching tabs between SFX and Files preserves the current SFX focus state. In Neutral no key reaches the MML text pane or grid: text/grid inputs (printable characters other than `?`/`[`/`]`, Enter, Backspace, Delete, arrows, PageUp/PageDown, Home/End) are ignored, `[` / `]` cycle SFX ↔ Files, `?` opens help, paste is ignored, non-text SFX-tab commands (F2, F5, F6, F7/F8, Ctrl+G, Ctrl+B, Ctrl+T, Ctrl+1..4, Alt+octave) and document shortcuts still work, and the header shows `focus neutral`. Text owns all printable keys including `?`, `[`, `]` as typed MML and Tab moves to Grid. Grid keeps its tracker keys, `?` opens help, `[` / `]` cycle SFX ↔ Files (replacing the close message), and Tab moves to Neutral. The command-cell overlay opened from Grid keeps its own key and paste capture. While SFX mode is active, bracketed paste into the SFX document applies only on the SFX tab in Text focus or inside the command-cell overlay and is ignored on Files even when the SFX focus state is Text; ordinary paste on music pages, dialogs, Chat input, and Library editors is unchanged. The cursors stay visible only in Text focus.

**Blocked by:** 02: Enabled-tab gating, SFX entry only from Files, layered key dispatch

**Status:** ready-for-agent

- [ ] Focus ring cycles Neutral → Text → Grid → Neutral with Tab and reverses with Shift+Tab; header indicator shows neutral/Text/Grid (`focus neutral` for Neutral); the text-pane cursor appears only in Text focus.
- [ ] Every SFX mode entry, New SFX, and SFX document open/switch starts Neutral; switching SFX ↔ Files tabs preserves the SFX focus state.
- [ ] In Neutral, text/grid inputs are ignored and the document is unmodified; `[` / `]` cycle SFX ↔ Files, `?` opens help, bracketed paste is ignored, and non-text SFX commands + document shortcuts still work.
- [ ] In Text focus, `?`, `[`, `]` and other printable characters are typed into the selected voice (repeat syntax authorable); Tab moves to Grid.
- [ ] In Grid focus, grid keys work, `?` opens help, `[` / `]` cycle SFX ↔ Files, and Tab moves to Neutral; the command-cell overlay retains its own key and paste capture.
- [ ] Bracketed paste into the SFX document applies only on the SFX tab in Text focus or inside the command-cell overlay; it is ignored on Files (even when the SFX focus state is Text) and in Neutral/Grid; paste on music pages, dialogs, Chat input, and Library editors is unchanged.
- [ ] Help topic and hint text for the SFX tab reflect the three-state focus ring and bracket behavior; existing tests that pinned Text-default entry, grid-bracket close message, and `?` precedence are updated/replaced.
- [ ] Formatter is clean and affected tests are green.
