# 01: Compressed song and template round-trip

**What to build:** Saving a song or a template writes one gzip-compressed stream (level 9, mtime 0, no filename/comment, canonical pretty JSON plus trailing newline). Opening either reads it back unchanged, and `Apply to song` accepts it. Every existing plain-JSON song and template still loads, and the next save rewrites it compressed. The Songs and Configs listings populate from compressed files through the unchanged load path. Settings and `export/music.json` stay plain.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] A saved song and a saved template begin with the gzip magic `1f 8b` and reload as an equal document
- [x] The decoded payload is the same canonical pretty JSON plus trailing newline the writer produced before the change
- [x] A legacy plain-JSON song and a legacy plain-JSON template both load, and saving the loaded document writes the gzip form
- [x] The Songs and Configs tables still show title, BPM, bars, patterns and library counts for compressed files
- [x] The three existing tests that read the saved file as JSON text (embedded-library assertion, template page's name check, invalid-file fixtures built from saved bytes) are updated to decompress or go through the model
- [x] The two byte-stability tests compare the decoded payload instead of the encoded file bytes
- [x] The settings file and `export/music.json` are byte-for-byte as they are today
- [x] Quality gate passes
