# 02: Refuse bad compressed files

**What to build:** A file whose gzip stream is corrupt, truncated, contains trailing bytes after the member, or decodes to more than 64 MiB is refused with a decompression error shown on the status line as `cannot decompress <path>: <reason>`. Decoding stops at 64 MiB + 1 rather than allocating the whole payload. A stream that decompresses to non-JSON still fails as a parse error, and to invalid song data as a validation error. Opening any of these leaves the open document, filename, dirty flag and undo history untouched.

**Blocked by:** 01.

**Status:** done

- [x] Corrupt, truncated and trailing-bytes streams each load as the decompression error, not as a parse error
- [x] A stream decoding past 64 MiB is refused, and the decode stops at the cap instead of buffering the payload
- [x] A valid gzip stream holding non-JSON produces the existing parse error; a valid stream holding invalid song data produces the existing validation error
- [x] The message is `cannot decompress <path>: <reason>` on the status line, with no new dialog
- [x] A corrupt-gzip case is added to the internal invalid-file test and leaves the document, filename, dirty flag and undo history untouched
- [x] A failed write still leaves the previous file byte-identical
- [x] Quality gate passes
