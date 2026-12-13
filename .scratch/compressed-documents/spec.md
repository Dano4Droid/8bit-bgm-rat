# Compressed Song and Template Files

**Status:** ready-for-agent

## Problem Statement

A song file carries its whole library plus every pattern, serialized as pretty-printed JSON. That is roughly 40–70 KB per song, with almost all of the volume coming from repeated keys, ids and step objects. The files are large enough to be awkward to share (chat, email, pasting) and to accumulate on disk, even though they contain very little actual information.

## Solution

Song (`.bgmrat`) and template (`.bgmrat-config`) files are written as a single gzip-compressed stream instead of plain JSON. The compressed bytes replace the JSON text as the file's whole contents; the file names and extensions stay exactly the same. The JSON document inside is unchanged, still pretty-printed and in canonical key order, so the format and schema version remain what they are today. The app detects the encoding by the gzip magic bytes on load, so every existing plain-JSON song and template keeps loading. Settings and the `export/music.json` export are untouched.

The result is a roughly 10× smaller file — indicatively, the four raw library source files total 27,649 B and compress to about 2.1 KB at gzip level 9, while a saved song also carries converted library items and patterns — at the cost of the file no longer being readable with a text editor; `gzip -d` or the app is needed to inspect it.

## User Stories

1. As a composer, I want each song I save to take a fraction of its current disk space, so that a folder of songs stays small.
2. As a composer, I want to share a song by pasting it into chat or attaching it to an email, so that the recipient does not have to transfer tens of kilobytes of repetitive JSON.
3. As a composer, I want the song file to keep the `.bgmrat` name and extension, so that nothing about how I find, move or back up my songs changes.
4. As a composer, I want song files I saved with earlier versions of the app to keep loading, so that the change does not strand my existing work.
5. As a composer, I want saving an old song to automatically produce the new compressed form, so that I do not need a conversion step.
6. As a composer, I want template files to compress the same way, so that library snapshots are equally small.
7. As a composer, I want the settings file to remain a small plain-text file, so that nothing about it changes.
8. As a composer, I want `export/music.json` to remain plain JSON, so that the Python app can still play my exports.
9. As a composer, I want `Save`, `Save As`, `Save from song` and template creation to all write compressed files, and `Open` and `Apply to song` to read both compressed and legacy files, so that no save path silently writes the old format and no read path rejects the new one.
10. As a composer, I want a save that fails to leave the previous file exactly as it was, so that a problem never corrupts a good song.
11. As a composer, I want a corrupt or truncated file to be refused with a clear error instead of loading garbage, so that I know the file itself is the problem.
12. As a composer, I want opening a bad file to leave my currently open song untouched, so that a bad file cannot cost me work.
13. As a composer, I want the Songs and Configs listings to keep showing titles, BPM, bars and counts, so that compression is invisible there.
14. As a composer, I want the Songs and Configs listings to stay responsive, so that many songs in a folder do not make the app feel slow.
15. As a composer, I want switching tabs to keep behaving as it does today, so that compression changes nothing about navigation or refresh.
16. As a composer, I want `F5` and the `Refresh` button to keep meaning "rescan the folder", so that externally added or removed files still appear and disappear.
17. As a composer, I want the file's internal format and version fields to keep their current meaning, so that a compressed file and a plain file with the same schema are the same document.
18. As a composer, I want the app to reject a decompressed payload that is not a valid song, so that a valid gzip stream is not a way to bypass validation.
19. As a composer, I want a hostile compressed file that would decompress to an enormous payload to be refused rather than exhausting memory, so that opening an untrusted file cannot crash the app.
20. As a composer, I want the error to name the file and say it cannot be decompressed, so that the refusal is understandable without knowing gzip exists.
21. As a composer, I want to inspect a file with `gzip -d` or the app when something is wrong, so that debugging does not require the app's source.
22. As an implementing agent, I want the encoding and decoding to live in the shared storage layer, so that every load and save path gets it without per-page changes.
23. As an implementing agent, I want the compression to be pure Rust, so that the Windows MSVC build needs no new C toolchain.
24. As an implementing agent, I want the decoded JSON to remain canonical, so that existing round-trip and equality assertions keep their meaning.
25. As an implementing agent, I want the compressed bytes to be explicitly *not* a determinism contract, so that a change of crate or compression level is not a breaking change.
26. As a test author, I want to assert the on-disk magic bytes and reload the document, so that both the encoding and the round-trip are covered without testing codec internals.
27. As a test author, I want a committed plain-JSON fixture written by the test itself to load, so that legacy compatibility is proven without shipping a binary fixture.
28. As a test author, I want a corrupt and a truncated gzip stream to fail as a load error, so that the failure path is covered at the storage seam.
29. As a test author, I want the end-to-end save→export→reload path to exercise a compressed file on disk, so that the whole shell keeps working.
30. As a maintainer, I want the specification's file-model and loading sections updated, so that the documented contract matches the code.
31. As a maintainer, I want the existing out-of-scope list to keep excluding alternative export formats, so that compression does not become a backdoor to add one.
32. As a maintainer, I want no caching introduced in the listing pages, so that compression does not add a new staleness class of bugs.
33. As a maintainer, I want it documented and tested that older app builds cannot read newly saved files, so that a downgrade surprise is a named consequence rather than an assumed compatibility.
34. As a test author, I want saving a legacy file that was just loaded to produce the gzip form, so that the upgrade-on-next-save promise is asserted directly.

## Implementation Decisions

### Container

- The file's whole contents are a gzip (RFC 1952) stream: magic `1f 8b`, standard header, deflate payload, CRC and length trailer. There is no envelope, no base64, no zip archive, and no second file.
- Extensions are unchanged: `<name>.bgmrat` for songs, `<name>.bgmrat-config` for templates. No new extension and no rename-on-save.
- The stream is written with a deterministic, tool-friendly header: modification time 0, no original file name, no comment, no extra field. This is for reproducible behavior, not a byte-identity guarantee: the contract is the decoded document, not the encoded bytes.
- The file contains exactly one gzip member. A valid member followed by trailing bytes is a decompression error, not silently ignored and not concatenated (`GzDecoder`, not `MultiGzDecoder`).

### Encoding and decoding

- Loading reads the file bytes once. If they begin with `1f 8b` they are gunzipped; otherwise they are parsed as JSON exactly as today. Anything else is not a special case — non-gzip bytes take the legacy JSON path and produce the existing parse error if they are not JSON.
- Saving always writes gzip, for both songs and templates. Legacy plain-JSON files are not rewritten on load; the next save compresses them.
- The payload is the same JSON document as today: canonical serde key order, pretty-printed, followed by one trailing newline. Whitespace is kept because it is nearly free inside the compressed frame and keeps `gzip -d` output readable.
- Decompression is bounded: the decoded payload is capped at 64 MiB. Decoding runs through a limiter that produces at most 64 MiB + 1 bytes; the moment a byte past the cap appears, decoding stops and the file is refused. Gunzipping everything and then checking the length is not acceptable — the cap exists to prevent the allocation. A stream that is invalid, truncated, has a bad checksum, contains trailing bytes, or exceeds the cap is refused with the new decompression error class.
- The cap applies to the gzip path only: a legacy plain-JSON file is read and parsed exactly as it is today.
- A payload that decompresses successfully but fails JSON parsing or schema validation is *not* a decompression error: it flows through the existing parse and validation classes and messages.

### Schema and compatibility

- `format` and `version` keep their current values and meanings. The schema is unchanged; compression is transport, so there is no version bump and no new validation branch.
- The encoding is chosen by magic bytes, never by the version field, so a hypothetical future schema version does not have to answer "compressed or plain?".
- The codec is `flate2` at compression level 9. `flate2` is already in the dependency graph and feature unification already enables its pure-Rust `zlib-rs` backend alongside `miniz_oxide`; whichever pure-Rust backend resolves, no C compiler, CMake or new system library enters the build, and this change adds no new compiled dependency. Do not spend effort pinning the backend: the contract is "pure Rust, level 9", not a specific backend crate.

### Errors

- Add a load-error variant for a bad compressed stream, displayed in the existing load-refusal style as `cannot decompress <path>: <reason>`, routed through the existing open-error path (a status-line message, not a dialog). The variant needs no song-vs-template kind: the shared reader does not know it, and the existing message suite does not communicate one either.
- A failed save of compressed bytes keeps the existing guarantees: the temporary file is written and only a successful rename replaces the target, so any failure leaves the previous file byte-identical. The existing serialize-error path covers turning the document into JSON; in-memory gzip encoding cannot fail, so it introduces no new save-error variant.
- Nothing changes for the settings file or the export.

### Unchanged behavior

- The Songs and Configs pages still call the same load functions for titles, BPM, bars, patterns and library counts. The refresh triggers are unchanged: app construction, `F5`, the `Refresh` button, and rename/delete/template-New/save-template-from-song. `Save As` writes the new file but does not refresh the list — that is current behavior and stays as it is. No cache is added.
- All file operations remain confined to the working directory and use the existing path helpers and atomic writer.
- `export/music.json` stays uncompressed, atomically written, and byte-compatible with the Python app.
- `.bgmrat-settings` stays a small plain-text JSON file.

### Documentation

- The specification's file-model, loading, saving, error-class and test-seam sections are updated to state that song and template files are gzip streams, that plain JSON is still accepted on load, and that encoded-byte identity is not a contract. Seam 8 changes from "byte-identical JSON after a second round-trip" to "byte-identical *decoded* JSON"; the file-model and loading sections must also stop calling song files plain JSON, and the invalid-load wording changes from "error dialog" to the status-line message the code actually uses.

## Testing Decisions

Good tests here assert external behavior through the storage API and the shell: what bytes appear on disk, what a load returns, which error class a bad file produces, and that app state is untouched on a failed load. They do not call a compression helper directly, assert a particular deflate bitstream, or pin compressed file sizes.

### Seam A — storage document API

Test through `load_song`, `save_song`, `load_template` and `save_template`, following the existing round-trip tests for songs and templates.

- A saved song and a saved template begin with `1f 8b`, and reloading each returns an equal document.
- A legacy plain-JSON file that is loaded and then saved is written as a gzip stream with the same decoded document.
- The decoded payload is the same canonical pretty JSON plus trailing newline as the pre-compression writer produced; decompressing in the test and comparing bytes proves the inner document did not change.
- A file written as plain pretty JSON by the test (simulating every pre-compression file) still loads, for both songs and templates.
- A corrupt stream, a truncated stream, and a stream that exceeds the 64 MiB decoded cap each load as the decompression error, not as a parse error.
- A gzip stream whose payload is not JSON, and one whose payload is JSON but invalid as a song/template, produce the existing parse/validation errors.
- A failed atomic write leaves the previous compressed file byte-identical.
- Saving the same document twice yields equal documents on reload; encoded bytes are allowed to differ and no test asserts their equality. The existing `song_saves_and_reloads_byte_stably` and `template_saves_and_reloads_byte_stably` tests must therefore drop their `assert_eq!(fs::read(&path), first)` file-byte assertion and compare the decoded payload (or the document) instead — keeping it would pin the codec's bitstream, which this spec explicitly does not contract.
- A valid gzip member followed by trailing bytes is refused as a decompression error.

### Seam B — end-to-end shell

Extend the existing end-to-end test that creates, generates, edits, saves, exports and reloads a song in a temp working directory:

- After save, the song file on disk starts with the gzip magic and the export is still plain JSON.
- Reloading through the shell returns the same song.

The corrupt-open/untouched-state assertion does not belong at this seam: `tests/end_to_end.rs` is an external test with no access to the app's undo stack, and it currently has no failure-path case. Put it in the existing internal test `every_invalid_song_file_leaves_the_open_document_untouched` (app test module), adding a corrupt-gzip case beside the malformed/format/version/invalid cases and, if undo is asserted, observing it behaviorally (a prior edit still reverts with undo after the refused open) rather than adding a public accessor.

### Prior art

- `song_saves_and_reloads_byte_stably` and `template_saves_and_reloads_byte_stably` for the round-trip and on-disk shape assertions, with their file-byte equality replaced by decoded equality.
- The invalid-file tests in the storage modules for error-class assertions.
- `every_invalid_song_file_leaves_the_open_document_untouched` (app test module) for the refused-open/untouched-state assertion.
- `tests/end_to_end.rs` (seam 17) for the full happy-path lifecycle.

### Existing tests that must change

These currently assume the on-disk file is JSON text and will fail once saves compress; the plan must update them rather than discover them in the gate:

- `song_file_embeds_the_whole_library` — decompress the saved bytes before the `from_utf8` / `"libraries": {` assertion, or assert the embedded library through the loaded document.
- `every_invalid_song_file_leaves_the_open_document_untouched` — build the "good" bytes and the altered cases by serializing the model (or by decompressing the saved file) instead of feeding raw gzip bytes to `serde_json`.
- The template-page test that reads a saved song and asserts `from_utf8_lossy(...).contains("<name>z")` — decompress first, or assert through the loaded document.

## Out of Scope

- Compressing `.bgmrat-settings` or `export/music.json`.
- Changing any extension, adding a sidecar file, or wrapping the payload in JSON/base64 or a zip archive.
- A migration command, dual-write, or a compatibility mode: old files load, new saves compress, nothing else.
- Encrypting or otherwise obscuring song contents beyond compression.
- Byte-identical compressed output across saves, platforms, or dependency versions.
- Caching, background scanning, or changing when the Songs/Configs pages refresh.
- A schema/version bump or any change to validation rules.
- Any new export format.

## Further Notes

- Indicative measurement: the four raw library source files total 27,649 B and gzip level 9 compresses them to roughly 2.1–2.3 KB (≈12:1). That is raw source data, not the converted library bundle a saved file contains, so the size of a real saved song/template must be measured from an actual save during implementation rather than derived from these numbers.
- `gzip` and Python's `gzip`/`zlib` are available on the development machine, so debugging files needs no new tooling; there is no `zstd` CLI, one reason gzip was chosen over zstd/brotli.
- The `target/` directory must not be cleaned; it holds the extracted SDL2 tree that pyxel's build needs. This change adds no new compiled crate (`flate2` and its backends are already in the graph) and does not touch that setup.
- Compressed files are binary: `grep`, editor search and `git diff` no longer show song contents. This is an accepted, explicit cost.
- Forward compatibility is explicitly not provided: an older build reading a newly saved file fails with a parse error because the bytes are not JSON. There is no version negotiation and no dual-write.
- The gate's clippy/fmt/test commands are unchanged; no new test harness is needed. Tests decompress with the same `flate2` dependency.
