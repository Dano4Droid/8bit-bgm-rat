# 01: Scope the Generator form to its target

**What to build:** The Generator overlay shows only the rows and actions its target can use, and nothing else changes. Opened for the whole song (`g` on the Song page, or a Library preset's `Apply`), it renders the whole-song field rows and the single action `Generate song`: `pattern chord` and `pattern entry` are gone. Opened for one pattern (the pool's `Generate` button), it renders the pattern field rows and the actions `Generate pattern` and `Rebuild accompaniment`: `bars`, `share identical`, `bass final bar`, `drums final bar` and `chord progression` are gone. `preset`, `seed`, `transpose`, `keep notes`, the timing rows, the remaining bass and drums rows, the tone rows, the melody rows and `default layout` stay visible in both. Every other row rule — cycling, typed digits, `Backspace` zeroing, transpose commit, preset writes, hidden values staying seeded from the song generator, the provenance-only final bars in a new pattern's origin, `Ctrl+R`/`Ctrl+Shift+R`/`Ctrl+B` from either form — behaves exactly as it does today. There is no user toggle, no reveal key and nothing persisted.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] The song form renders the whole-song field rows and `Generate song` only; it renders no `pattern chord`, `pattern entry`, `Generate pattern` or `Rebuild accompaniment`.
- [x] The pattern form renders the pattern field rows and `Generate pattern` plus `Rebuild accompaniment`; it renders no `bars`, `share identical`, `bass final bar`, `drums final bar` or `chord progression`.
- [x] The known-common rows render in both forms, and each rendered label shows its own value (a label/value pair after a hidden row must not shift).
- [x] `Up`/`Down` wrap across only the visible rows and never land on a hidden row or a removed action.
- [x] `Enter` on an offered action row runs that action; a row the form does not offer is unreachable, not merely inert.
- [x] Digits, `Backspace`, transpose commit and preset application behave exactly as before on the rows that remain; a preset still writes the same fields on both forms, including fields the current form does not show.
- [x] Hidden rows keep the values seeded from the song generator, and pattern generation still records the provenance-only final start bars and `share identical` in the new pattern's origin settings.
- [x] `Ctrl+R`, `Ctrl+Shift+R` and `Ctrl+B` still work while either form is open, `Ctrl+B` still rebuilding the selected pool pattern from the song form.
- [x] Whole-song generation still commits the whole generator block from the rows the song form shows, and no model, storage, generator or provenance behaviour changes.
- [x] The app test harness's shared row-index helper resolves a row against the open form's visible list, so every test built on `select_row` keeps selecting the row it names.
- [x] Both end-to-end tests that wrap from `bars` with `Up` presses to reach `Generate song` are re-counted against the shorter song form, including the one that would otherwise press `Enter` on `use 16ths` and silently stop generating.
- [x] Overlay tests cover both forms' row sets and action sets, visible-only navigation, the offered action running, `Ctrl+B` from the song form, and the kept editing rules; no test enumerates the internal row lists.
- [x] Quality gate passes from the project's configured shell.
