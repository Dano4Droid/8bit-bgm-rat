# 01: Multi-page help pager and current topics

**What to build:** The `?` help overlay becomes an ordered, height-aware pager instead of one fixed list. Global, Songs, Configs and Song content move into topic data, and unmodified `Up`/`Down` moves one page at a time with clamping and a page indicator. Long entries wrap, narrow widths stack, topics flow continuously across pages, continuation pages repeat `(cont.)` headings, and resizes re-paginate and clamp. Help still opens at page one, closes with `Esc` or `?`, keeps the piano strip live, blocks content/tab clicks, and swallows all other keys. Existing help-content assertions are migrated to walk pages, and the README help section/key notes document paging.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] The help body is ordered topic data with binding entries; page boundaries are never hand-authored. Topic order starts Global, Songs, Configs, Song, with the current bindings preserved and the Lists group replaced by per-screen topics.
- [x] Opening help resets to page one; unmodified `Up`/`Down` page backward/forward and clamp at the first and last page; `Ctrl`/`Alt`/`Shift` arrows stay swallowed; `Esc` and `?` close from any page; every other key is ignored.
- [x] With one page the title is exactly `Help — keymap`; with more than one page it is `Help — keymap (n/m) · ↑/↓ pages`. The indicator and hint consume no inner content row.
- [x] Topics flow continuously across pages, so one page can carry the end of one topic and the start of the next, or several short topics. Blocks are whole entries/subheadings; a page never ends on a heading or subheading except in tiny internal areas. A continuation page starts with the topic title suffixed ` (cont.)`, and repeats the active subheading if the split falls inside one.
- [x] Long entries wrap on word boundaries with a hard-break fallback; wrapped lines align to the action column. The key column is derived once across the whole keymap from the longest key label; when the width cannot hold it plus one action character, entries render stacked with key on its own line and indented action lines. An entry taller than a page splits at wrapped line boundaries and repeats its key label with ` (cont.)`.
- [x] Zero inner body rows/columns renders no body and reports one inert page. One or two inner rows use plain wrapped-line slices with no orphan/continuation guarantee. Three or more rows use the normal rules, falling back to slices when the heading chain plus its first entry block cannot fit.
- [x] Rendering recomputes page count each frame, clamps the stored page index when a resize reduces it, and writes the count back; opening resets index zero and count one; input before the first draw is inert.
- [x] Help remains a content-area overlay: `current_screen()` still picks Help ahead of Tracker and Generator; the strip stays visible and live, including key audition, octave-arrow clicks and active drag state; tab and content clicks remain blocked; opening help over Tracker/Generator preserves the overlay underneath; no wheel or extra paging keys.
- [x] Existing Song rename and Song replace help tests walk all pages and keep their Song-page F2, `p`, `Shift+P` and Lists F2 assertions.
- [x] Render-seam tests cover first page `Global`, repeated paging through every current topic, continuous flow, continuation titles, short-height splits, wrapping, stacked narrow layout, single-page title/inertness, resize clamping, and strip clicks while help is open.
- [x] Input-seam tests cover paging/clamping, modified arrows ignored, close from any page, reopen reset, and tab/tab-click swallowing.
- [x] README Help (overlay) and key notes describe `Up`/`Down` paging, the page indicator, close keys and current coverage; the input-precedence wording stays a capture contract.
- [x] Quality gate passes from the project's configured shell.
