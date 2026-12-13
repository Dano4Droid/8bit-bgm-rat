# 01: Scaffold & terminal skeleton

**What to build:** The repo compiles a Rust binary that starts a full-screen terminal app and restores the terminal on exit. There is no app behaviour yet beyond an empty frame: `Cargo.toml` with the spec's dependency list (ratatui/crossterm, serde/serde_json, rand/rand_xoshiro, thiserror, anyhow, dev tempfile; pyxel-core at the pinned rev with `sdl2_static`; no `midir`), `src/main.rs` as wiring only (terminal setup/restore, event loop skeleton), a typed top-level error, and the audio trait defined but unimplemented. Dependencies resolve and the SDL2/MSVC build settles.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] `cargo build` succeeds from a `vcvars64` shell, including the `pyxel-core` SDL2 build (or the `sdl2_dynamic` fallback per the spec's contingency)
- [ ] Running the binary enters the alternate screen, renders a frame into a `TestBackend` without panic in a test, and restores the terminal on exit
- [ ] The audio trait compiles as a declaration; no audio implementation exists yet
- [ ] `src/main.rs` contains wiring only (≤100 lines, no business logic)
- [ ] Quality gate passes: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` from a `vcvars64` shell
