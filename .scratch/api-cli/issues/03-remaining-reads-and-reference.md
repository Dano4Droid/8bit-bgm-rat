# 03: Remaining reads and the command reference

**What to build:** The rest of the read surface, plus the standalone reference a maintainer reads. `library` lists each of the seven families with its count and one `id name` line per item, including empty families. `generator` prints one `key = value` line per field in API order, with null as `-`, meter as `num/den` and layout as space-separated `sub:`/`drums:`/`reverb:` booleans — never raw nested JSON. `songs` prints a table of name, title, bpm, bars, patterns and modified time with null as `-`. `playback` prints kind and looping. `settings` prints input octave. Every command honours `--json`. A short reference under the module's directory documents all commands, the display spelling mapping, the exit codes and the curl fallback.

**Blocked by:** 01.

**Status:** resolved

- [x] `library` prints all seven families in API order, each with its count and id/name rows, and renders an empty family as a count of zero with no rows.
- [x] `generator` prints every field as `key = value` in API order, with `null` as `-`, meter as `num/den`, layout as three booleans, and no raw nested JSON.
- [x] `songs` prints the documented columns with a null timestamp as `-`.
- [x] `playback` prints kind and looping; `settings` prints the input octave.
- [x] Each command prints the full compact envelope under `--json` and maps API failures to exit `1`/`3` as specified.
- [x] The command reference covers every command, the display spelling mapping, the exit codes, the fourth environment variable and the curl fallback.

## Findings

Implemented in `ae965cf` (`docs/api/bgmrat_api.py`, `docs/api/README.md`,
`docs/api/tests/test_remaining_reads.py`). `READ_OPS` is now exactly
`("get_song", "get_library", "get_song_generator", "list_songs", "get_playback", "get_settings")`;
the Python AST test and the Rust drift test both stay green.

Decisions:

- `playback` with no song open: the API returns `looping: null`
  (`Option<bool>`), rendered as `looping = -`, consistent with the
  null-as-dash rule elsewhere; documented in the README and tested.
- `songs`: a null `bpm` (unreadable song file) also renders as `-`,
  alongside the specified null-timestamp dash.
- `generator`: nested values are shaped by structure (a `num`/`den`
  object as `num/den`, a `sub`/`drums`/`reverb` object as the three
  booleans); an unrecognised nested object is `unreachable`, never
  raw JSON. Booleans render lowercase `true`/`false`.
- The pattern-table alignment was extracted into `_table_lines`,
  now shared by `patterns`/`song` and `songs`; existing exact-output
  tests pin the pattern table's behaviour.

Carve-outs (accepted, not fixed):

- Standards review flagged the `library`–`settings` dispatch in
  `main` as a repeated switch (renderer dict plus per-command
  `call(...)` literals). The literal call sites are load-bearing:
  the spec's drift guard requires every read operation to appear as
  a literal first argument to `call(...)` (the variable form is
  reserved for the `op` passthrough), so the suggested single
  `{command: (operation, renderer)}` map would break the AST test
  by design. Kept, matching the pre-existing `song` branch style.
- Standards review also noted repeated `FakeTransport`/`run_cli`
  boilerplate across the new tests; this matches the style of the
  two existing test files and was left as-is.

Reviews (skill://code-review, two axes, fixed point `5874a76`):

- Standards: **no hard violations.** The 636-line module is covered
  by its recorded single-file waiver (this ticket completes the read
  surface the waiver anticipated); two judgement-call smells above.
- Spec: **correct, no defects.** Minor additions (null-`bpm` and
  null-`looping` dashes) match real API `Option` fields, are
  documented and tested.

Verification: Python suite 60 tests OK (`python -m unittest discover
-s docs/api/tests`); `cargo test` 863 passed + 2 integration, 0
failed, 2 ignored; `cargo fmt --check` clean; `cargo check
--all-targets` clean, zero warnings.
