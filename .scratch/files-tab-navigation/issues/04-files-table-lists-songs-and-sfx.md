# 04: Files table lists songs and SFX in one combined table

**What to build:** The Files table becomes one flat list covering both document kinds. Songs come first, then SFX; each group is sorted case-insensitively by name. Every row carries a `kind` column (`song` / `sfx`). Columns are `name | kind | BPM | bars | patterns | modified`; SFX rows render `-` for BPM, bars, and patterns without parsing the SFX documents, while song rows keep their existing metadata. SFX rows come from a stateless listing over the workspace SFX folder so they appear with no active SFX document (a missing SFX folder yields zero SFX rows). Selection and scrolling are one window across the combined list (arrows, PageUp/PageDown, Home/End, mouse row select, wheel). The list is refreshed whenever the Files tab becomes active; if one source fails to list, that group is empty and an error status is shown while the other group still renders.

**Blocked by:** 02: Enabled-tab gating, SFX entry only from Files, layered key dispatch

**Status:** ready-for-agent

- [ ] Files table shows all songs first then all SFX, each group sorted case-insensitively by name, with a `kind` column (`song` / `sfx`) and columns `name | kind | BPM | bars | patterns | modified`; SFX rows show `-` for BPM, bars, and patterns; song rows keep existing metadata (display title when present else name).
- [ ] SFX rows appear in music mode with no active SFX document; an empty workspace or missing SFX folder yields zero SFX rows; creation controls remain available.
- [ ] One selection and scroll window spans both groups; arrows, PageUp/PageDown, Home/End, mouse row click, and wheel move it across the combined list and the combined list scrolls/renders correctly beyond a page.
- [ ] Opening/switching to the Files tab refreshes both groups; a failing source empties only its group and shows an error status while the other group still renders.
- [ ] Existing Files/Songs page tests are updated to the combined table contract (rows, headers, selection, mouse) and new App-seam tests cover composition, sorting, kind/placeholder rendering, empty workspace, and per-source failure.
- [ ] Relevant help text describes the Files table's kind column and SFX rows; formatter is clean and affected tests are green.
