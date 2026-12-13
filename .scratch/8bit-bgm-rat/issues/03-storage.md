# 03: Storage

**What to build:** Songs (`<name>.bgmrat`, self-contained with embedded library), templates (`<name>.bgmrat-config`), and `.bgmrat-settings` load and save in the working directory with atomic writes. Settings path is injectable so automated tests never `chdir`. Every load-failure path (missing, corrupt, wrong version, out of range) yields the default or a clean refusal without touching state.

**Blocked by:** 02.

**Status:** ready-for-agent

- [ ] Settings round-trip in a temp directory via the injected path; missing, corrupt, wrong-version and out-of-range files each yield the default without an error (seam 6)
- [ ] A song saves and reloads byte-stable; the library is embedded in the song file
- [ ] Templates save as snapshots; nothing reads one file from another (no config reference)
- [ ] A failed atomic write leaves the previous file byte-identical (story 7)
- [ ] Every invalid-file load case leaves state untouched
- [ ] Quality gate passes
