# 02: Model & built-in defaults

**What to build:** The in-memory document model exists: song and library structs, template wrapper, ids, layout enum (the source's five optional combinations plus bare `none`; `sub`+`reverb` invalid), note enums and lane step objects (five named lanes with explicit `note`, `null` for holds), validation, defaults conversion, and the `.bgmrat-settings` model (persisted input octave only). The four built-in library JSON sources are copied to `assets/defaults/` and embedded with `include_str!` to construct the built-in library. No file I/O yet.

**Blocked by:** 01.

**Status:** ready-for-agent

- [ ] A song and a template round-trip through serde, including a pattern with two `chord_spans` and every lane object serialized with an explicit `note` (`null` for a hold); byte-identical JSON after a second round-trip with canonical key order (seam 8)
- [ ] A drum pattern's `null` hold cell round-trips as `null` (source string `"0"` converts to `null`)
- [ ] Built-in library counts: 8 presets, 24 chords, 8 bass, 8 drums, 63 rhythms, 16 tones, 6 instruments (seam 9)
- [ ] Invalid layouts are rejected; settings file validation (version, ranges) is testable before storage exists
- [ ] Quality gate passes
