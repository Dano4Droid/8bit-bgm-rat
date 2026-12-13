# 11: Integration & manual pass

**What to build:** The end-to-end path works: load/open a song, generate 12 bars, enter a shared pattern, edit it, confirm all slots update, save, export `export/music.json`, reload. The full quality gate is green, and a manual TUI pass runs from a temp cwd (settings path injectable, no `chdir` in tests). Remaining seams that span pages (failure paths, save independence at scale) verified here if not fully covered earlier.

**Blocked by:** 09, 10.

**Status:** ready-for-agent

- [ ] Integration seam: manual pass script completed — create song, generate 12 bars, edit a shared pattern, confirm slot updates, save, export, reload (seam 17's happy path)
- [ ] Failure-path seam: quitting dirty (Save / Discard / Cancel with Cancel aborting), every invalid-file load case leaves state untouched, undo stack stops at 100, copy/transpose add nothing to it, failed atomic write leaves the previous file byte-identical (seam 17)
- [ ] Full quality gate passes from a `vcvars64` shell: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- [ ] `cargo run` from a temp cwd launches with audio (or the documented `audio unavailable` fallback), all five tabs navigable, export lands in the temp cwd
- [ ] `code-review` run over the whole implementation; blockers and majors fixed
