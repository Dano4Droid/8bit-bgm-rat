# Multi-page help overlay

Status: ready-for-agent

## Problem Statement

The `?` help overlay is the app's only in-app keymap, but it is a single hand-written list
covering Global, Lists and Song. The Library, Export, Tracker, Generator, popups, dialogs
and mouse interactions are undocumented there, so the overlay cannot answer “what can I
press here?” for most of the app. It is also one fixed 22-line block: at a 100×30 terminal
it exactly fills the bordered content area, and on shorter terminals the bottom bindings
are silently clipped. There is no way to reach the missing lines, no indication that
content exists below the border, and no structure that can absorb the full keymap.

## Solution

Turn the help overlay into an ordered set of topic sections flowed into pages inside the
same content-area overlay. `Up` and `Down` move one page at a time, clamped at the first
and last page. Topics flow continuously: a page can carry the end of one topic and the
start of the next, and a topic title appears where it falls. Only a page that continues a
split topic repeats that topic's title with ` (cont.)`, so a split never leaves the reader
without context. The content is expanded into a complete keyboard reference plus a mouse
topic: Global, Songs, Configs, Song, Library, Export, Tracker, Popups, Generator,
Dialogs and Mouse, in that order.

The page builder reflows to the current content area. It wraps long entries to the
available width and splits between complete entries at the available height, so every
binding stays reachable on short and narrow terminals. The border title reports the
position (`Help — keymap (2/4) · ↑/↓ pages`) only when more than one page exists. The
overlay still opens with `?`, closes with `Esc` or `?`, keeps the piano strip visible and
live, swallows every key except `Esc`, `?`, `Up` and `Down`, and still blocks content and
tab mouse actions while strip actions stay live. Reopening help starts at page one; a
resize while it is open re-paginates and clamps the current page.

## User Stories

1. As a composer, I want to open the full keymap with `?` from anywhere, so that I can
   learn the app without a manual.
2. As a composer, I want `Up` to show the previous help page, so that I can move back
   through the keymap without leaving the overlay.
3. As a composer, I want `Down` to show the next help page, so that I can discover
   bindings beyond the first screen.
4. As a composer, I want paging to stop at the first and last pages, so that the overlay
   never wraps me from the end back to the start unexpectedly.
5. As a composer, I want the border to show the current page and total, so that I know
   more help exists and where I am.
6. As a composer, I want the page indicator and navigation hint hidden when everything
   fits on one page, so that a short keymap does not show meaningless paging chrome.
7. As a composer, I want help to reopen at page one, so that a quick lookup always starts
   at the global bindings.
8. As a composer, I want the first page to cover global bindings, so that tab switching,
   saving, undo and quit are always the first thing I see.
9. As a composer, I want a Songs page, so that opening, renaming, deleting and refreshing
   song files does not require remembering the README.
10. As a composer, I want a Configs page, so that creating, saving, applying, renaming,
    deleting and refreshing templates is discoverable.
11. As a composer, I want a Song page, so that pool and arrangement editing, playback,
    the play range, undo and the generator entry points are all listed.
12. As a composer, I want a Library page, so that focus, list editing and every
    sub-editor's controls are discoverable.
13. As a composer, I want the Library page to identify Presets, Chords, Bass, Drums,
    Rhythms, Tones and Instruments separately, so that I can find the rules for the
    sub-editor I am in.
14. As a composer, I want an Export page, so that I know how to write `music.json` and
    when exports are refused.
15. As a composer, I want a Tracker page, so that note entry, rests, holds, transposes,
    range anchors, playback, copy/paste and regeneration are listed.
16. As a composer, I want a Popups page, so that the pattern-info, tone editor, params
    and chord-span editor bindings are listed without cluttering the Tracker page.
17. As a composer, I want a Generator page, so that row movement, toggles, seed and bar
    entry, transpose commit, generation, rebuild and shortcuts are discoverable.
18. As a composer, I want a Dialogs page, so that the dirty prompt, confirmations and
    text prompts share the common movement and confirm keys, with each prompt type's
    starting focus and text-editing differences documented.
19. As a composer, I want a Mouse page, so that clicking rows, cells, buttons and tabs,
    right-clicking a cell, wheel scrolling, dragging play-range handles, clicking strip
    keys and octave arrows, and the mouse-blocking tiers are documented next to the
    keyboard.
20. As a composer, I want the complete keymap to be present rather than sampled, so that
    “complete” is true for every screen, overlay, popup and dialog.
21. As a composer, I want long binding descriptions to wrap at the window edge, so that
    narrow terminals do not truncate the meaning of a key.
22. As a composer, I want wrapped continuation lines aligned with the action column, so
    that an entry still reads as one binding.
23. As a composer, I want pages to break between complete entries, so that a key and its
    description are not separated across pages unless a single entry is taller than a
    whole page.
24. As a composer, I want no page to end with a bare topic heading, so that the next page
    never starts with unexplained continued text, except in tiny content areas where
    reachability wins.
25. As a composer, I want continuation pages to repeat the topic heading with
    `(cont.)`, so that a page always says which part of the keymap it belongs to.
26. As a composer, I want headings and subheadings to stay with at least one entry, so
    that the Library and Popups sub-sections remain readable when split, except in tiny
    content areas where reachability wins.
27. As a composer, I want every binding reachable on a short terminal, so that resizing
    never makes help permanently clip content.
28. As a composer, I want a resize while help is open to re-paginate and clamp the
    current page, so that I do not land on a blank or out-of-range page.
29. As a composer, I want `Up` and `Down` to be inert when the keymap fits on one page,
    so that navigation does nothing surprising.
30. As a composer, I want `Esc` and `?` to remain the only close keys, so that paging
    never accidentally dismisses help.
31. As a composer, I want every other key to stay swallowed while help is open, so that
    paging cannot mutate the page behind the overlay.
32. As a composer, I want the tab row and content clicks still blocked while help is
    open, so that the overlay keeps its input contract.
33. As a composer, I want the piano strip to stay visible and live while help is open, so
    that I can audition notes while reading the keymap.
34. As a composer, I want help opened from the Tracker or Generator to cover the overlay
    and return to it on close, so that reading help does not discard my work context.
35. As a developer, I want the help body to be ordered topic data, so that adding a
    binding or a topic does not require hand-maintaining page boundaries.
36. As a developer, I want one page-building path shared by every help topic, so that
    wrapping, continuation headings and clamping have one implementation.
37. As a developer, I want paging state to live on the app like other overlay state, so
    that the shell dispatch and whole-shell render seam stay the only integration points.
38. As a developer, I want the help content to remain hand-authored rather than generated
    from key handlers, so that this change does not introduce a second dispatch model.
39. As a maintainer, I want the README help and key sections plus the authoritative app
    spec updated, so that the documented key contract matches the overlay.

## Implementation Decisions

- **Content model.** The help body becomes an ordered list of topics. Each topic has a
  title and body blocks; body blocks are subheadings and binding entries. A binding entry
  is a key label plus an action label, rendered in the existing two-column style (indent,
  key column, action column). Blank lines separate subheadings and groups. Topic order is
  fixed: Global, Songs, Configs, Song, Library, Export, Tracker, Popups, Generator,
  Dialogs, Mouse.
- **Coverage.** Each topic is the full reference for its area, not a sample. The Library
  topic uses subheadings for Focus, Sub-tabs, Lists, Editor, Actions, Presets, Chords,
  Bass, Drums, Rhythms, Tones and Instruments, including shared name-editor keys, `p`
  preview, and action-bar movement/run keys. The Popups topic uses subheadings for Pattern
  info, Tone editor, Params and Chord-span editor. The Dialogs topic covers the dirty
  prompt (starts on Cancel), confirmations (start on the last option) and text prompts
  (text editing plus commit/cancel). The Mouse topic covers click, right-click, wheel,
  play-range handle dragging and the collapsed-range tie rule, strip audition and octave
  arrow clicks, and the three blocking tiers: dialogs/pattern-info block all mouse;
  tracker/generator/help block content and tab clicks; the strip stays live. Entries are
  taken from the documented README contract and the current handlers; no new key binding
  is introduced outside help, and plain `Up`/`Down` while help is open is the only new
  help-only binding.
- **Rendering shape.** The help overlay remains a bordered content-area widget with the
  same top title baseline `Help — keymap`. With more than one page the title becomes
  `Help — keymap (n/m) · ↑/↓ pages`; with one page it stays exactly `Help — keymap` and no
  navigation hint is shown. No inner content row is spent on the indicator.
- **Pagination.** Topics flow continuously; a page may carry the end of one topic and the
  start of the next, or several short topics. Page contents are computed from the current
  content rectangle, not cached across frames. The key column width is derived once across
  the whole keymap from the longest key label (two-space indent, key label, gap) and used
  for every topic and page. When the inner width cannot hold that key column plus at least
  one action character, entries render stacked: the key label on its own line (wrapped if
  needed), then action lines indented two spaces. Action text wraps on word boundaries
  with a hard-break fallback for a word longer than the action column, and wrapped lines
  align to the action column. The builder then fills pages with whole blocks (topic
  titles, subheadings, entries); a page never ends on a heading or subheading. If a topic
  continues, the next page starts with the topic title suffixed ` (cont.)`; if the split
  falls inside a subheading section, that subheading is repeated below the continuation
  title. A single entry taller than a full page is split at wrapped line boundaries so it
  remains reachable; its continuation repeats the key label with ` (cont.)` and continues
  the action text (aligned to the action column, or indented in the stacked layout).
- **State.** The app gains the current help page index and the page count last computed by
  the renderer. Opening help resets the index to zero and the count to one; construction
  also defaults the count to one, so input before the first draw is inert. `Up`/`Down` are
  handled only inside the existing help-open input branch, before the overlay-swallow
  return, and clamp against the stored count. The renderer recomputes the count from the
  current content rectangle, clamps the index if a resize reduced the count, and writes
  the count back.
- **Input contract.** While help is open, only `Esc`, `?` and unmodified `Up`/`Down` have
  meaning. `Up`/`Down` with Ctrl, Alt or Shift remain swallowed and do not page. All other
  keys are ignored. Content and tab mouse actions remain blocked, while the piano strip's
  key audition, octave-arrow clicks and any active range-drag state stay live exactly as
  they do for the other content-area overlays. No wheel paging, no `PageUp` / `PageDown`,
  no `Left` / `Right`, no `Home` / `End`.
- **Tiny content areas.** The shell still owns degradation. Let the inner body be
  `width - 2` by `height - 2` inside the border. With zero inner width or height there is
  no body to page: the overlay renders nothing in the body, reports a single page, and
  `Up`/`Down` are inert. With one or two inner rows, pages are plain slices of the wrapped
  physical line stream with no heading-repeat or orphan-heading guarantees; every line
  remains reachable in order. With three or more inner rows, the normal rules apply
  whenever the heading chain plus its first entry block fits on a fresh page; if a wrapped
  entry still cannot fit the heading chain beside it, the builder falls back to plain
  physical line slices for that page.
- **Existing contracts unchanged.** `current_screen()` still selects Help ahead of the
  Tracker and Generator overlays. The strip, tab row and hints are untouched. Opening
  help from the Tracker or Generator leaves those overlays in place underneath, and
  closing help reveals them again. The mouse registry's existing overlay behavior and
  strip liveness are not changed.
- **Docs.** Update the README Help (overlay) section to describe `Up`/`Down` paging, the
  page indicator, the close keys and the complete topic list. Add a help-open `Up`/`Down`
  note to the README key table/key section without putting a help-only binding under the
  “applies everywhere” claim, and update the README help capture wording only where the
  new paging keys change it. In the authoritative app spec, update the help user story,
  the overlays paragraph and the Keymap section to include paging and complete topic
  coverage; leave the input-precedence sentence as a capture contract.
- **No generated keymap.** The body stays hand-authored data. Tests assert rendered
  behavior and representative coverage, not equivalence with the key handlers. Drift
  between help and handlers remains a manual review concern and is explicitly accepted.

## Testing Decisions

- A good test drives observable behavior through the two existing seams the user already
  drives: the whole-shell render seam (render the app into a `TestBackend` at a chosen
  width/height and inspect rows) and the shell input seam (`App::handle_key` through the
  existing `press` helpers). Tests should assert page content, page indicator, closure,
  clamping and strip visibility; they should not assert private page-builder internals.
- No new test seam is introduced. Paging is exercised by rendering at terminal sizes that
  force multiple pages, pressing `Down`/`Up`, and rendering again. In-crate tests may read
  the app's page index/count to confirm clamping, as existing tests read other overlay
  state.
- Prior art: the registry-driven whole-shell render test, the existing help toggle test,
  the shell input tests for overlay precedence and tab/tool click swallowing, and the
  rendered-buffer `row_text` helper.
- Render tests:
  - At 100×30, opening help shows `Global` first, the title contains `(1/`, and the
    strip rows and hints remain visible.
  - Repeated `Down` reaches every topic heading in order; repeated `Up` returns to page
    one. No page starts with `(cont.)` without a preceding split topic. A tall render puts
    multiple topics on one page; a short render splits one topic across pages.
  - At a short height (e.g. 80×24), a topic split produces a continuation page whose first
    line carries the topic title and `(cont.)`; no page's last content row is a heading or
    subheading.
  - At a narrow width, a long action wraps on word boundaries instead of clipping, its
    continuation stays in the action column, and a width too small for the key column
    switches to the stacked entry layout.
  - The single-page case is forced with a tall render; the title is exactly
    `Help — keymap`, contains no page counter or `↑/↓`, and `Up`/`Down` leave the index at
    zero.
  - A resize while open shrinks the page count and clamps an out-of-range page to the new
    last page; no render panics.
  - While help is open, clicking a strip key still auditions and clicking a strip octave
    arrow still shifts the octave; tab and content clicks do nothing.
- Input tests:
  - `?` opens help at page zero; `Down` advances, `Up` retreats, both clamp at the ends.
  - `Esc` and `?` close from any page; `Ctrl+Up`, `Alt+Down` and other modified arrows
    stay swallowed; other keys do not close or change page.
  - Closing and reopening resets to page zero.
  - While help is open, a tab click and a tab-switching key still do nothing, but `Up` /
    `Down` do not reopen or close help.
- Existing content tests: the Song rename and Song replace help assertions currently read
  only the first 100×30 render and will fail once Song is not on page one. Migrate both to
  walk all pages (using the renderer's page count), concatenate the rendered text and keep
  the same assertions (Song-page F2, `p`, `Shift+P`, and the Lists F2 line). Add Song
  rename and pattern info to the coverage assertions below.
- Content coverage tests: the rendered text across all pages contains each topic heading,
  every required subheading (Library Focus/Sub-tabs/Lists/Editor/Actions and all seven
  sub-editors; Popups Pattern info/Tone editor/Params/Chord-span editor; Dialogs dirty
  prompt/confirmations/text prompts) and a representative binding from each topic (global
  save, Songs rename, Configs apply, Song replace, Library chord entry, Export enter,
  Tracker transpose, popup params, Generator regenerate, dialog confirm, mouse wheel).
  These guard against a topic or required section being dropped, not against every
  individual line.
- The full gate remains the project's formatter, linter and test command from a
  `vcvars64` shell.

## Out of Scope

- Any new binding inside help other than `Up`/`Down` paging, or any theme, search,
  jump-to-topic menu, table of contents or hyperlink behavior.
- Mouse-wheel paging, clicking arrows or page indicators, or help-page scrollbars.
- `PageUp` / `PageDown`, `Left` / `Right`, `Home` / `End` or numeric page jumps.
- Remembering the last page across close/reopen, or opening help at the active tab's
  topic.
- Generating help from the key handlers, extracting keymaps into a registry, or adding a
  test that proves every handler has a help line.
- Changing the shell's content-area size, strip, tab row or hint row.
- Changing any key behavior outside the help overlay.

## Further Notes

- The full keymap is materially larger than the old 22 lines. On an 80×24 terminal it will
  be several pages; that is expected, and the page indicator plus repeated headings are
  what keep it navigable.
- The longest existing key label is `Ctrl+Shift+Backspace` (19 characters), which exceeds
  the old 17-character key field. The renderer derives the key column once across the
  whole keymap rather than hard-coding the old spacing; the mouse labels and other
  shortcuts do not widen it further.
- At very narrow widths the border title itself can clip. This is accepted; paging and
  entry wrapping (with the stacked fallback below the key-column threshold) still work,
  and the title is the first thing to gain width when the terminal grows.
- Help content remains deliberately hand-authored. This avoids coupling the help renderer
  to input dispatch and keeps this feature confined to the overlay, its app state, input
  handling, tests and docs.
