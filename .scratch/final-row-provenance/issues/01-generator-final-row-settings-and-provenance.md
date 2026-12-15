# 01: Generator final-row settings and whole-song provenance

**What to build:** The Generator form gains `bass final bar` and `drums final bar`, and whole-song generation uses them to choose each bar's `basic` or `final` bass and drum row. Every generated pattern records both effective choices on its generator provenance. Defaults preserve today's bass and drum step content, `0` means never, drums repeat every fourth bar after their start, and choice-inclusive sharing plus repeat-bar handling keep provenance honest. Old songs load with the new settings and choices defaulted.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] The song generator and per-pattern generator parameter snapshot carry both final start bars, defaulting to `8` and `4` when absent, and shared generator range validation accepts `0..=256` for both the song block and every pattern origin.
- [x] New-song creation, the preset-seeded Generator form and direct constructors set `8`/`4` explicitly; applying a preset leaves both values unchanged; presets gain no fields.
- [x] The Generator form shows `bass final bar` after `bass quantize` and `drums final bar` after `drums`. Digits accumulate, Backspace zeroes, values clamp to `0..=256`, `0` renders as `never`, `Left`/`Right` are no-ops like the `seed`/`bars` rows, `Enter` is a no-op here, and editing drops the preset shortcut.
- [x] Whole-song bass uses `final` from its start bar onward; drums use `final` from their start bar and every fourth bar after it. `0` disables final for that lane, and a start beyond the song length produces no final.
- [x] At the default settings the chosen rows match the old rules (bass final at bar 8; drums final every fourth from bar 4) and generated bass and drum step content is unchanged apart from pattern identities that choice-inclusive sharing may split.
- [x] Each pattern origin records its bass and drums row choice. Identical-bar sharing compares those choices with steps, chord spans and layout, so equal content with different choices stays separate.
- [x] A repeat bar's bar data carries the source bar's choices, so a later content-identical bar cannot adopt a pattern whose stored choice conflicts with the row that produced its steps.
- [x] Old song files without the new fields load with `8`, `4`, and `basic`/`basic`; a hand-edited start outside `0..=256` is refused by song validation.
- [x] Generator-seam and serialization tests cover the row rules, provenance, defaults, validation, repeat bars and choice-inclusive sharing; the existing accidental-duplicate sharing fixture is adjusted so it still tests content sharing.
- [x] Help and README document the two Generator rows, `0 = never`, whole-song-only scope, and the unchanged default behaviour.
- [x] Quality gate passes from the project's configured shell.
