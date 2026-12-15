# 03: Overlay, popup, dialog and mouse help topics plus final docs

**What to build:** The complete keymap is finished with the Tracker, Popups, Generator, Dialogs and Mouse topics. Popups covers Pattern info, Tone editor, Params and Chord-span editor. Dialogs distinguishes the dirty prompt (starts on Cancel), confirmations (start on the last option) and text prompts (text editing plus commit/cancel). Mouse covers click, right-click, wheel, play-range handle dragging and the collapsed-range tie rule, strip audition and octave arrows, and the three blocking tiers. Coverage tests assert every topic, required subheading and representative binding across all rendered pages. README and the authoritative app spec are updated to the shipped complete keymap and paging contract.

**Blocked by:** 01 (Multi-page help pager and current topics), 02 (Library and Export help topics).

**Status:** done

- [x] The Tracker topic covers cursor movement and wrapping, note/drum palette entry, holds and rests, transpose, range anchors, playback and play-start, copy/paste, regenerate/rebuild, undo/redo, chord-span editor entry, tone-editor/params entry and playback refusal.
- [x] The Popups topic has subheadings Pattern info, Tone editor, Params and Chord-span editor, each covering movement, toggles/edits, close keys and refusal rules.
- [x] The Generator topic covers row wrapping, cycling/toggling, seed and bar entry, transpose commit, Generate song/pattern and Rebuild accompaniment, shortcuts, `Esc` and seed-retention behavior.
- [x] The Dialogs topic covers the dirty prompt's Cancel focus, confirmation options and last-option focus, and text prompts' editing, commit/cancel and inline error behavior.
- [x] The Mouse topic covers left click on rows/cells/buttons/tabs, right-click clearing library cells, wheel scrolling, play-range handle dragging and the collapsed-range tie rule, strip key audition and octave arrows, and the blocking tiers (dialogs/pattern-info block all; tracker/generator/help block content/tab while strip stays live).
- [x] Topics and entries match the documented README contract and current handlers; no new key behavior is introduced outside help.
- [x] Content coverage tests across all pages assert every top-level topic heading, every required subheading (Library sections, Popups sections, Dialogs prompt types) and representative bindings from every topic, including Song rename and pattern info.
- [x] The larger body still paginates without orphan headings or clipping; single-page and multi-page title rules, wrap/stack, continuation headings and resize clamping remain covered.
- [x] README Help (overlay) and the key section document the complete topic list, `Up`/`Down` paging, page indicator and close keys; any help-only key note is not mislabeled as global.
- [x] The authoritative app spec's help user story, overlays paragraph and Keymap section describe paging and complete topic coverage; the input-precedence sentence remains a capture contract.
- [x] Quality gate passes from the project's configured shell.
