# 03: Compressed lifecycle end to end and design-doc update

**What to build:** The full shell lifecycle runs against compressed files: create, generate, edit, save, export, reload in a temp working directory, with the saved song beginning with gzip magic and the export still plain JSON. The authoritative design spec's file model, loading/saving rules, invalid-load wording and seam 8 are updated to the compressed contract. The manual pass runs from a temp cwd on the built binary.

**Blocked by:** 01, 02.

**Status:** done

- [x] The end-to-end test asserts the saved song starts with the gzip magic, the export is still plain JSON, and a reload returns the same song
- [x] The design spec states that song and template files are gzip streams, that plain JSON is still accepted on load, and that encoded-byte identity is not a contract
- [x] Seam 8 reads byte-identical *decoded* JSON, and the invalid-load wording matches the status-line message the code uses
- [x] The manual pass from a temp cwd creates a song, generates, edits a shared pattern, saves, exports `export/music.json`, and reloads the compressed song
- [x] Quality gate passes
