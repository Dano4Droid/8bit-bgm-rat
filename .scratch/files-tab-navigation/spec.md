Status: ready-for-agent

# Files Tab, Document-Driven Tab Navigation, and Chat-Ready Tab Seams

## Problem Statement

Top-level tabs are the app's main navigation, and `[` / `]` cycle between them. The SFX tab breaks that model:

- Reaching the SFX tab — by bracket cycling or by click — immediately runs the unsaved-song guard, drops the current song from memory, and creates a new untitled SFX document. A navigation key has document-destroying side effects.
- On entry the MML text pane owns the keyboard, so the next `]` (or any printable key, including `?` and `[`) is typed into Voice 1 instead of continuing to switch tabs or opening help.
- Saved SFX files are managed by a separate overlay picker (`Ctrl+O`) that only exists inside SFX mode. From music mode there is no way to browse, open, rename, or delete an SFX file, and the same file-management rules live in two places (the Songs tab for songs, the picker for SFX).
- Tab gating is scattered across the key dispatch, tab switching, mouse handling, and rendering, so a future tab that must stay enabled while an SFX is active (Chat) would require touching several unrelated places.

## Solution

Rename the top-level **Songs** tab to **Files** and make it the single file-management surface for both **songs** and **saved SFX documents**: one table with a `kind` column, with buttons to create, open, save, rename, delete, and refresh, plus keyboard access (`n` = New Song, `N` = New SFX, Enter = Open, F2 = Rename, Del = Delete, F5 = Refresh).

All tabs always stay visible in the tab row. A single enabled-tab predicate decides which tabs are currently functional:

- **Music mode** (a song is the active document): every tab is enabled except SFX, which is greyed and inert. SFX mode is entered **only** from Files — by creating a new SFX or opening a saved SFX row — after the existing dirty-song guard. Once entered, the SFX tab becomes active immediately.
- **SFX-active mode**: only **SFX** and **Files** are enabled. All music tabs (Configs, Song, Library, Export, Chat) are greyed and blocked with the existing `Close SFX to return to music` message. Files remains reachable so the user can load another song or another SFX; opening the other kind runs the dirty-SFX guard and activates the destination document's tab.
- Bracket cycling skips disabled tabs in both modes. Clicking a disabled tab shows status feedback only and does not switch.

The in-SFX `Ctrl+O` picker is removed; Files is the one place to manage both document kinds. Document-level shortcuts (save, save-as, new, close, undo/redo, export, quit) keep working on either enabled tab while an SFX is active; editor-only shortcuts and unmodified keys belong to the active tab. Key dispatch is layered so the active tab owns page keys instead of a global "SFX mode swallows everything" intercept.

SFX file persistence, validation, overwrite/confirmation, and active-binding rules remain owned by the SFX service; song file operations stay in the existing operation layer. The Files page is a view over both sources.

A later spec will enable the Chat tab alongside SFX. This spec builds the two seams that make that a localized change — the enabled-tab predicate and layered per-tab dispatch — without changing any Chat behavior.

## User Stories

1. As a user, I want the tab row to always show every tab in the existing order, so that the layout never shifts when SFX is or isn't active.
2. As a user in music mode, I want the SFX tab to be greyed out, so that I can see it exists without activating a document by landing on it.
3. As a user in music mode, I want `[` / `]` to skip the greyed SFX tab (Export → Chat on Windows, Export → Files wrap elsewhere), so that cycling never creates or drops a document and never types a bracket into Voice 1.
4. As a user in music mode, I want clicking the greyed SFX tab to show `Open or create an SFX in Files` without switching tabs, so that the tab is discoverable and inert.
5. As a user in the Files tab, I want a **New SFX** button and `N` key that run the dirty-song guard and open a new untitled SFX with the SFX tab active, so that entering SFX is deliberate and keyboard reachable.
6. As a user in the Files tab, I want a **New Song** button and `n` key that run the dirty guard on the active document and open a fresh song with the Song tab active, so that creation matches the active-document guard rules.
7. As a user in the Files tab, I want selecting a saved SFX row and pressing Enter (or the Open button) to run the dirty-song guard, load that SFX, and make the SFX tab active, so that saved SFX files are one step away from music mode.
8. As a user with an SFX active, I want only the SFX and Files tabs enabled, and Configs, Song, Library, Export, and Chat greyed, so that music modes cannot be used against an SFX document.
9. As a user with an SFX active, I want clicking any greyed music tab to show `Close SFX to return to music` without switching, so that the mode lock is explained.
10. As a user with an SFX active and a non-text surface focused (neutral entry focus or the tracker grid), I want `[` / `]` to toggle between SFX and Files only, skipping every greyed music tab, so that bracket cycling stays within the enabled set.
11. As a user with an SFX active, I want to switch to Files without closing or guarding the SFX, so that I can pick another document while the current SFX stays open in memory.
12. As a user on Files with an SFX active, I want selecting another SFX row and opening it to run the dirty-SFX guard and load that SFX with the SFX tab active, so that switching SFX documents is safe.
13. As a user on Files with an SFX active, I want selecting a song row and opening it to run the dirty-SFX guard, close the SFX, open that song, and activate the Song tab with music tabs re-enabled and SFX greyed again, so that music and SFX documents can be switched in either direction.
14. As a user on Files with an SFX active, I want New Song (`n` / button) to run the dirty-SFX guard, drop the SFX, open a fresh song, and activate the Song tab, so that creating a song from SFX mode follows the same contract.
15. As a user on Files with an SFX active, I want New SFX (`N` / button) to run the dirty-SFX guard and replace the active SFX with a new untitled SFX, staying on the SFX tab, so that replacing an SFX document is consistent.
16. As a user, I want cancelling any guard dialog to leave me on the originating tab (Files when opened from Files; otherwise the current tab) with the active document and its dirty state untouched, so that backing out has no side effects.
17. As a user, I want a failed load (invalid or corrupt file) to show an error and leave me on the originating tab (Files) with the active document untouched, so that a bad file never corrupts the current work.
18. As a user with an SFX active, I want `Ctrl+W` (Close SFX) to keep its current behavior — dirty-SFX guard, drop the SFX, open a fresh untitled song, land on the Song tab, SFX greyed again — so that closing SFX is unchanged.
19. As a user, I want the Files table to list all songs first and then all SFX, each group sorted case-insensitively by name, with a `kind` column (`song` / `sfx`), so that both document kinds are visible and ordered predictably.
20. As a user, I want the Files columns to stay `name | kind | BPM | bars | patterns | modified` with `-` in song-only columns for SFX rows, so that the existing song metadata stays visible and SFX rows need no per-file parsing.
21. As a user, I want one selection moving across both groups with arrows, PageUp/PageDown, Home/End, and wheel scrolling, so that the table behaves like the current Songs page.
22. As a user, I want F2 or Rename to rename the selected row of either kind (preserving active-file binding rules — renaming the open file rebinds it) and refresh the list, so that renaming works the same for both kinds.
23. As a user, I want Del or Delete to confirm and delete the selected row of either kind (preserving active-file rules — deleting the open file leaves an untitled dirty document, keeping an active SFX in SFX mode) and refresh the list, so that deletion works the same for both kinds.
24. As a user, I want Save and Save As on Files to act on the active document (the song in music mode; the active SFX when an SFX is active), so that the buttons match the active document like they do today.
25. As a user, I want F5 or Refresh to reload both groups and clamp the selection, so that external file changes are picked up without a restart.
26. As a user, I want the Files table to be freshly loaded whenever the Files tab becomes active and after every file mutation, so that it never shows stale rows.
27. As a user, I want the in-SFX `Ctrl+O` picker removed, so that there is one file-management surface with one set of guards and rules.
28. As a user with an SFX active, I want document-level shortcuts (`Ctrl+Q`, `Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N`, `Ctrl+W`, `Ctrl+Z`, `Ctrl+Y`, `Ctrl+E`) to work on either the SFX tab or the Files tab, so that save, close, undo, and export don't depend on which enabled tab has focus.
29. As a user on the Files tab with an SFX active, I want also unmodified and F-keys (Enter, F2, Del, F5, arrows, `n`, `N`, `?`, `[`, `]`) to act as Files-page keys and not trigger SFX editor keys (F5 refreshes Files instead of toggling playback; F2 renames the selected row instead of the active SFX), so that tab-local keys are predictable.
30. As a user on the SFX tab, I want the SFX editor keys to keep working (F2 rename active SFX, F5 play, F6 loop, F7/F8 voices, `Ctrl+G`/`Ctrl+B`/`Ctrl+T`/`Ctrl+1..4`, `Alt+←/→` octave, text/grid editing), so that the editor's behavior does not regress outside the focus model changes below.
31. As a user on the Files tab, I want `?` to open help and `[` / `]` to cycle enabled tabs, so that shell keys keep their meanings on a page without a text input.
32. As a user, I want one-tab-away discoverability: the Files tab label reads `Files` and its page heading reads `Files in this folder`, its help topic is titled `Files`, and help/README describe the kind column, new keys, greyed tabs, and SFX entry through Files, so that documentation matches the UI.
33. As a maintainer, I want tab enablement decided by one predicate used by rendering, cycling, clicks, and tab switching (with all tab rectangles still registered for hit-testing), with the SFX-active branch the single place to add Chat later, so that enabling Chat during SFX does not require hunting scattered checks.
34. As a maintainer, I want key dispatch to be layered as global/overlay → document-level shortcuts → active-tab handler, replacing the unconditional SFX early return, so that a second enabled tab during SFX (Chat) can own its own keys without changing document shortcut logic.
35. As a maintainer, I want the user-facing and shared file-manager names renamed from Songs to Files (tab/screen, module, row, command, list id, app state) while song-specific operations keep song names, so that the code matches the Files concept and future file kinds are not mixed into song-named types.
36. As a maintainer, I want Chat's behavior completely unchanged in this spec — still greyed and blocked while SFX is active, with no Chat state/binding/API edits — so that the later Chat-in-SFX spec starts from a clean base.
37. As a user with an empty workspace (no songs or no saved SFX), I want the Files table to simply show the rows it has (zero SFX rows for a missing `sfx/` folder) with creation buttons/keys still available, so that first-run creation works.
38. As a user with an SFX active and the Files tab focused, I want the status line to keep describing the active SFX document, so that document identity/health feedback doesn't change when browsing files.
39. As a user opening, creating, or switching to another SFX document, I want the SFX tab to start in a neutral focus state where no pane owns printable keys, so that the next `[` / `]` cycles tabs or `?` opens help instead of typing into Voice 1, and keyboard input reaches the MML text pane only after I press Tab into it.
40. As a user editing SFX MML, I want Text focus to own all printable keys including `?`, `[`, `]` (so repeat syntax stays typable), and Tab to move from Text to Grid and from Grid back to neutral (Shift+Tab reverses), so that focus is predictable and brackets cycle tabs in neutral and Grid focus.
41. As a user, I want bracketed paste into the SFX document to apply only when the SFX tab is active with Text focus (or inside the command-cell overlay), so that paste never mutates a voice pane that does not have the keyboard.

## Implementation Decisions

### Tab model and enabled-tab predicate

- Introduce a single App-level enabled-tab predicate as the only source of truth for: tab-row dim styling, `[` / `]` cycling, mouse tab clicks, tab switching, and any other tab gating. No scattered per-call-site tab checks remain. All tab rectangles stay registered for hit-testing; the predicate decides styling and whether a click switches tabs or only emits status feedback.
- Truth table:
  - Active document is a song (music mode): every tab in the tab cycle is enabled except SFX.
  - Active document is an SFX: only SFX and Files are enabled; all other tabs (Configs, Song, Library, Export, and Chat where present) are disabled.
- The tab cycle order is unchanged; cycling moves to the next/previous **enabled** tab, wrapping, in both modes. Non-Windows still omits Chat from the cycle and tab row.
- Clarify the invariant that the SFX tab can be active only while an SFX document exists; the tab being enabled/active is derived from the active document and tab state, not from an implicit entry action.
- Chat's inclusion in the SFX-active enabled set is explicitly left to the later Chat spec: the predicate's SFX branch carries a comment naming it as the extension point; Chat stays disabled in this spec.
- Greyed tabs render with a dim style (not the active highlight); active-tab styling is unchanged. Clicking a disabled tab runs no switch and sets status: in SFX mode the existing `Close SFX to return to music` message; in music mode `Open or create an SFX in Files`.
- Tab switching refuses disabled tabs with the same status feedback and no state change. The old "switching to the SFX tab enters SFX" branch is removed: entering SFX happens only through the Files actions/mode-transition flows below.
- The hint row follows the active tab and focus: Files shows Files keys even while an SFX is active; the SFX tab shows SFX-tab keys adapted to the current focus state; music pages keep their existing hints.

### Key dispatch layering (Chat-ready seam)

- Replace the current unconditional "SFX active ⇒ hand every key to SFX handling" early return with layered dispatch, in order:
  1. Existing top-level precedence guards unchanged (dialog, song-info, help overlay).
  2. The SFX command-cell overlay, when open, retains its own key and paste capture.
  3. Document-level shortcut layer, selected by the active document kind:
     - **Song document (music mode)**: existing music shortcuts remain unchanged, including `Alt+←/→` input octave and Chat's existing global chords.
     - **SFX document**: quit, save, save-as, new (see below), close SFX, undo, redo, export SFX. These SFX document shortcuts run regardless of which enabled tab is active (SFX or Files).
  4. Active-tab handling for the remaining keys:
     - **Files**: the Files page owns unmodified and F-keys (below); `?` opens help; `[` / `]` cycle enabled tabs (skipping disabled tabs).
     - **SFX**: focus-aware. In **Text** focus the text pane consumes all printable keys including `?`, `[`, `]` before any help or tab-cycle handling, and Tab moves to Grid; in **Neutral** and **Grid** focus, `?` opens help, `[` / `]` cycle enabled tabs (skipping disabled tabs), and `Tab` / `Shift+Tab` moves the focus ring; everything else on the SFX tab is owned by the SFX editor's focus model.
     - **Music pages**: existing page handlers, their existing shell handling for `?` and `[` / `]`, and existing music-mode shortcuts (`Alt+←/→` input octave, Chat's existing chords) unchanged.
     - **Chat**: existing focus precedence (input focus keeps owning printable keys, transcript focus keeps shell handling); unchanged and not reached while SFX is active in this spec.
- Document-level shortcuts while an SFX is active (work on SFX tab and Files tab): quit, save, save-as, new SFX, close SFX, undo, redo, export SFX.
- **New shortcut rule**: `Ctrl+N` follows the active document kind and shares the same guard, transition, and destination-tab behavior as the New actions: in music mode it is New Song (dirty-song guard → fresh song → Song tab active); while an SFX is active it is New SFX (dirty-SFX guard → new untitled SFX → SFX tab active). The Files keys `n` = New Song and `N` = New SFX always select the kind explicitly and follow the same transition/destination-tab rules.
- SFX editor-only shortcuts stay bound to the SFX tab: convert to grid, tempo, trim, voice select `Ctrl+1..4`, octave `Alt+←/→`, rename active SFX (`F2`), play (`F5`), loop (`F6`), add/remove voice (`F7`/`F8`), the focus ring, and the text/grid key handling.
- The Files page owns its keys when active: arrows/PageUp/PageDown/Home/End move selection, Enter opens the selected row, F2 renames the selected row, Del deletes the selected row, F5 refreshes, `n` = New Song, `N` = New SFX, `?` opens help. `[` / `]` cycling is handled by the shell layer (skipping disabled tabs).
- `Ctrl+O` is unbound after picker removal: it never opens a picker and behaves like any other unbound key on the active surface.

### SFX focus model (neutral entry focus)

- SFX tab keyboard focus is a three-state ring: **Neutral → Text → Grid → Neutral**. `Tab` advances, `Shift+Tab` (BackTab) reverses. Every entry into SFX mode (from music via New SFX or opening a saved SFX), every New SFX, and every open/switch of an SFX document lands in **Neutral** (replacing the old Text default at every view-state reset site). Switching tabs between SFX and Files within SFX mode preserves the current SFX focus state; returning to the SFX tab keeps whichever focus state it had.
- **Neutral**: no key reaches the MML text pane or grid — inputs the text or grid surfaces would handle (printable characters other than `?`/`[`/`]`, Enter, Backspace, Delete, arrows, PageUp/PageDown, Home/End) are ignored. `[` / `]` cycle enabled tabs (SFX ↔ Files), `?` opens help, bracketed paste is ignored. SFX-tab commands that are not text or grid entry still work: F2 rename active, F5 play, F6 loop, F7/F8 add/remove voice, Ctrl+G convert, Ctrl+B tempo, Ctrl+T trim, Ctrl+1..4 voice select, Alt+←/→ octave, and the document-level shortcuts. The header focus indicator shows `focus neutral`.
- **Text**: owns all printable keys including `?`, `[`, `]` (typed MML — repeat sections must stay authorable); Tab moves to Grid. Bracketed paste inserts into the selected voice only when the SFX tab is active and Text focus holds the keyboard.
- **Grid**: existing tracker grid keys; `?` opens help; `[` / `]` cycle enabled tabs (SFX ↔ Files) instead of showing the close message; Tab moves to Neutral. The command-cell overlay opened from Grid keeps its own key and paste capture until it closes.
- While SFX mode is active, bracketed paste into the SFX document applies only on the SFX tab in Text focus or inside the command-cell overlay; it is ignored on Files and in Neutral or Grid focus. Paste on ordinary music pages, dialogs, Chat input, and Library editors is unchanged.
- The cursor rendering continues to appear only in Text focus; the existing header focus indicator gains the neutral value `focus neutral`.

### Files tab

- Rename the Songs tab/screen/module/row/command/list-id/app-state identity to Files/file-manager names; song-specific operations keep song names. User-facing strings change: tab label `Files`, heading `Files in this folder`, help topic titled `Files`, README/hints. The tab's position in the tab row/cycle is unchanged (first).
- The Files table is one flat list: songs first, then SFX, each group sorted case-insensitively by name. Each row carries a kind (`song` or `sfx`); columns are name, kind, BPM, bars, patterns, modified; SFX rows render `-` for BPM, bars, and patterns. Song rows keep their existing metadata (display title when present else name, BPM, bars, patterns, modified). SFX rows use the SFX list's name and modified time.
- The list is assembled from two existing sources: the song-list operation for songs and the SFX layer's saved-file listing for SFX. No SFX file operations are migrated into the song operation layer. SFX file persistence, validation, overwrite/confirmation, name validation, and active-file binding rules remain owned by the SFX service/storage layer.
- SFX file operations work without an active SFX document: listing, renaming, and deleting saved SFX files from Files in music mode run through a stateless SFX path over the workspace SFX folder (service-level file functions or a transient SFX service over the workspace), not through the active-document service instance. When an SFX is active and the selected row is that open document, rename/delete additionally apply the active-file rebinding/clearing rules. Row actions take the explicit file name from the selected row instead of picker state.
- Files state is a single selection and scroll window over the combined list (no per-kind selection). List refresh rebuilds both groups; the selection follows the same file (kind + name) when it still exists, otherwise clamps the previous index to the new length, and scroll clamps to keep the selection visible.
- Refresh the list whenever the Files tab becomes active and after every file mutation (open/new/save/save-as/rename/delete, entering/closing SFX) — no stale list when coming back from SFX. If one source fails to list, that group is empty and an error status is shown; the other group still renders.
- Buttons: `New Song`, `New SFX`, `Open`, `Save`, `Save As`, `Rename`, `Delete`, `Refresh`, in that order, registered for mouse clicks like today's Songs buttons.
- Action targets:
  - Open / Enter, Rename / F2, Delete / Del: require a selected row; with an empty table or no selection they are no-ops (no dialog, no status change).
  - Open / Enter: activate the selected row (see transition rules).
  - Rename / F2: prompt and rename the selected row's file (song or SFX), with the existing per-kind confirmation/validation/binding rules.
  - Delete / Del: confirm and delete the selected row's file, with the existing per-kind confirmation and active-file rules (deleting the open song clears binding and leaves an untitled dirty song; deleting the open SFX clears its filename/saved binding while the SFX editor stays open and dirty in SFX mode). After a delete of an inactive row, only the list changes.
  - Save / Save As: act on the active document (song in music mode; the active SFX when SFX is active), preserving existing behavior and prompts.
  - New Song (`n`/button), New SFX (`N`/button): run the transition/guard rules below.
  - Refresh (F5/button): re-list both groups.
- Mouse/focus behavior mirrors the current Songs page: row clicks select (single selection), wheel scrolls the combined list, button clicks run the same actions as the keys.

### Mode transitions and guards

- **Load before commit**: whenever opening a row replaces the active document, the destination file is read, validated, and decoded successfully before the active document is dropped or replaced. If the existing song open operation couples load and install, split the load/validate step from the install step so a failed load makes no changes of its own beyond whatever the user explicitly chose in the preceding guard (for example a chosen Save or Save As): the active document, its scoped runtime state, the current tab, and the selection remain in place and an error status is shown. The SFX layer already loads without mutating the active document; use the same load-first path for cross-mode SFX opens.
- Transition flow for activating a document from Files:
  - Open song row while a song is active: existing behavior (dirty-song guard if dirty → load and install the song → Song tab active).
  - Open song row while an SFX is active: dirty-SFX guard (Save / Discard / Cancel) → load/validate the song file → on success close/drop the SFX and install the loaded song → Song tab active; music tabs re-enable, SFX greys again.
  - Open SFX row while a song is active: dirty-song guard (Save / Discard / Cancel) → load/validate the named SFX file → on success drop the song and song-scoped state and install the loaded SFX as the active document → SFX tab active in Neutral focus.
  - Open SFX row while an SFX is active: dirty-SFX guard → load/validate the chosen SFX file → on success replace the active SFX document/editor state with the loaded one → SFX tab active in Neutral focus.
  - New SFX (`N`/button or `Ctrl+N` while an SFX is active): dirty guard on whatever document is active → new untitled SFX → SFX tab active in Neutral focus.
  - New Song (`n`/button or `Ctrl+N` in music mode): dirty guard on the active document (song or SFX) → new song → Song tab active (drops an active SFX).
- **Cancel semantics**: cancelling any guard leaves the originating tab and the active document (dirty state and in-memory state) untouched. Guards opened from Files stay on Files; guards opened from the SFX tab or another music tab (for example `Ctrl+N`, `Ctrl+W`, `Ctrl+Q` while on SFX) stay on that originating tab.
- Failure while loading (invalid name, corrupt/invalid SFX file, failed song load) shows the error status and leaves the user on the originating tab with the active document untouched by the load — scoped state and file binding stay as they were after any Save/Save As the user explicitly chose in the preceding guard; a failed load never drops or replaces the active document.
- Entering SFX mode uses Neutral focus and today's other SFX editor defaults (new/loaded document setup, grid state, undo history, loop/octave placeholders).
- Close SFX (`Ctrl+W`) is unchanged: dirty-SFX guard → drop the SFX → fresh untitled song → Song tab active; music tabs re-enable and SFX greys.
- Entering SFX from Files with a saved file requires a transition/guard path for "enter SFX and open this named file" alongside the existing "enter SFX with a new document" intent; follow the existing dialog intent/confirm-action pattern used for the dirty guard.

### Removing the in-SFX picker

- Delete the picker overlay's state, rendering, and key handling, its `Ctrl+O` binding, its help entries, and tests that exist only for the picker.
- Keep SFX-tab rename-active (`F2`) and close (`Ctrl+W`).
- All picker behaviors (open/switch, rename, delete, refresh, dirty guards on switching) remain available through Files row actions with the same underlying rules.

### Superseded decisions

This spec supersedes these decisions from the earlier SFX feature spec: entering SFX by selecting/cycling to the SFX tab; all non-SFX tabs blocked while an SFX is active (Files is now also enabled); the in-SFX Open picker overlay and `Ctrl+O`; SFX entry defaulting to Text focus / immediate typing-or-paste without a Tab key (entry now starts in neutral focus; paste into the SFX document applies only on the SFX tab in Text focus or inside the command-cell overlay); grid-focus brackets showing the close-status message (they now cycle enabled tabs, SFX ↔ Files); `?` help precedence (now opens help in neutral and Grid focus, types MML only in Text focus); and the UI/help wording that described SFX entry, focus, and tab gating. The SFX editor's text/grid model, bounds, playback, export, and file format are unchanged. Ordinary paste on music pages, dialogs, Chat input, and Library editors is unchanged.

## Testing Decisions

- **UI coverage uses the existing App-level UI behavior seam.** Exercise everything user-visible by driving the app through its existing test support (key dispatch, mouse dispatch, tab switching, rendering into the test backend) — never by unit-testing private helpers like the enabled-tab predicate directly. Test only observable behavior: tab enabled/disabled state via cycling, click, tab switching, and rendered dim/active styling; status messages; Files rows, grouping, kind column, selection; guard dialogs and their outcomes; loaded documents and active tab.
- **Behavior to cover at the App seam**:
  - Enabled-tab truth table in both modes observed through cycling (`[`/`]` skip disabled tabs), tab clicks, tab switching, and rendered tab labels/styles — including greyed SFX in music mode and the SFX+Files set in SFX mode.
  - Greyed-tab click feedback in both modes (no switch, correct status message).
  - Entering SFX via New SFX (`N`/button) and opening a saved SFX row from music, including dirty-song Save/Discard/Cancel, Cancel staying on Files, and SFX tab active on success; failed load leaving state untouched.
  - From Files with an SFX active: open another SFX, open a song, New Song, New SFX — each with the dirty-SFX guard, resulting active tab, and resulting music-tab re-enable/SFX-grey state.
  - `Ctrl+N` in both modes and on Files with an SFX active: same guard and destination-tab outcome as the matching New action.
  - Failed load from Files while a document is active (corrupt SFX, invalid song): error status, originating tab retained, active document/dirty state/binding untouched.
  - Cancel from a guard opened on Files stays on Files; Cancel from a guard opened on the SFX tab (new/close/quit) stays on the SFX tab with the document intact.
  - Status line still describes the active SFX document while the Files tab is focused in SFX mode.
  - Close SFX (`Ctrl+W`) still landing on the Song tab with a fresh song.
  - Files table composition: songs-then-SFX ordering, case-insensitive sorting, `kind` column values, `-` placeholders for song-only columns on SFX rows, empty workspace/missing `sfx/` folder, selection follows the same file across refresh or clamps when removed, one source failing leaves its group empty with an error status.
  - Files row actions for both kinds: Open/Enter, Rename/F2 (including active-file rebinding), Delete/Del (including active-file rules for song and SFX), Save/Save As acting on the active document, Refresh/F5, `n`/`N`, `?` help, no-ops on empty/no selection, and list refresh on tab activation/after mutations.
  - Key routing with an SFX active: document-level shortcuts work on both SFX and Files tabs; Files tab keys (Enter/F2/Del/F5/arrows/`n`/`N`/`?`) do not trigger SFX editor actions; SFX-tab editor keys remain unchanged; `Ctrl+O` opens no picker on either tab.
  - SFX focus model: every SFX entry (from music, New SFX, or switching the active SFX document — not moving between the SFX and Files tabs) starts neutral; in neutral and Grid focus `[` / `]` cycle SFX ↔ Files and `?` opens help with no voice/grid mutation; Neutral ignores Enter/Backspace/Delete/arrows/Home/End (except `?` help and `[`/`]` cycling) and keeps non-text SFX commands; Tab advances Neutral → Text → Grid → Neutral and Shift+Tab reverses; Text focus types `?`, `[`, `]` into the selected voice; bracketed paste into the SFX document applies only on the SFX tab in Text focus (ignored on Files even when the SFX focus state is Text) and inside the command-cell overlay, while ordinary music/dialog/chat/library paste is unchanged; switching SFX ↔ Files tabs preserves the SFX focus state; the header focus indicator shows neutral/Text/Grid and the hint row follows the active tab/focus.
  - Help/README-facing content through existing help-topic tests: topic titled Files with the new table/keys documented; Global/SFX topics explain greyed tabs, neutral focus, SFX entry through Files, and the enabled set during SFX.
- **Prior art**: existing App UI tests for bracket cycling/tab clicks, SFX mode transitions and guards, SFX editor focus/routing, Files/Songs page rows and actions, shell rendering and tab labels, help topics. Tests that pin the old behavior must be updated or replaced rather than kept alongside the new contract: bracket cycling into SFX, the typed-`]` assertion, Text-default/immediate-text-focus entry expectations, grid-focus bracket close-message assertions, all-non-SFX-tabs-blocked assertions, picker tests, tab-label/help-title assertions, and any API/SFX guard test setup that entered SFX by switching directly to the SFX tab (switch that setup to the new Files/New SFX or SFX-entry helper path).
- **Existing lower-level seams stay**: song operation tests and SFX service/storage tests remain as the coverage for file rules (rename/delete/open guards, overwrite/confirmation, binding); update only where behavior genuinely changed. No new test seam is introduced.

## Out of Scope

- Enabling Chat while an SFX is active, Chat input/key precedence during SFX, Chat history/sidecar binding for SFX documents, SFX-aware chat prompts/addenda, and SFX operations in the localhost HTTP API — all go in the later Chat-in-SFX spec.
- Folding templates/Configs into Files; any change to the Configs tab, Library tab, Export tab, Song tab, or music-mode file behavior beyond the Files rename and shared navigation changes.
- Migrating SFX file operations into the song operation layer or exposing SFX operations through the HTTP API.
- Changes to the SFX editor's MML text/grid editing semantics, MML grammar/validation, tracker, playback, export, undo/redo behavior, or saved SFX file format; changes to the song format.
- Changing Close SFX's landing behavior, the startup/dirty-guard semantics, or the one-active-document model.
- Editing or closing the earlier SFX feature's tracker files.

## Further Notes

- `[` / `]` remain shell-level tab cycling wherever the active tab does not own printable keys (music pages, Files, SFX neutral focus, SFX grid focus, Chat transcript focus). In the SFX text pane (Text focus only) they still type MML brackets so repeat syntax remains authorable; the focus ring guarantees a bracket key lands in the text pane only after the user deliberately Tabs into it.
- The Files table deliberately does not parse SFX documents on refresh; SFX rows show name and modified time only, and song-only columns render `-`.
- The SFX tab still appears in the tab row in music mode (greyed) and remains the first thing a user sees after opening an SFX from Files, starting in neutral focus so the next bracket key cycles or shows help rather than typing into Voice 1.
- The three-state focus ring (neutral → Text → Grid) is reflected in the SFX header focus indicator and in the SFX help topic; the existing text-pane cursor is shown only in Text focus.
- Mouse behavior for tabs/rows/buttons follows the existing registry pattern; disabled tabs are still drawn and clickable only for status feedback, never for switching.
- The enabled-tab predicate's SFX-mode branch and the layered key dispatch are the two extension points the later Chat spec will use; keep comments there naming that intent without adding Chat code now.
- Exact new user-visible strings pinned by this spec: page heading `Files in this folder`; music-mode disabled-SFX status `Open or create an SFX in Files`; neutral focus header label `focus neutral`. Other hint-row wording may adapt to fit the terminal width while naming the active tab's keys.
