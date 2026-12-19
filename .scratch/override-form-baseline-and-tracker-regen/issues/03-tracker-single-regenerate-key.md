# 03: Tracker single `Ctrl+R` regenerate key

**What to build:** The Tracker has one regenerate key: plain `Ctrl+R`. It always regenerates the current pattern using the retained overlay form verbatim — explicit retained seed if entered (sent with `keep_seed: false`), otherwise the retained `keep seed` toggle value; retained overrides and freeze toggles always applied. When there is no retained form for the current pattern, `Ctrl+R` keeps the existing plain behavior (next/new seed, no overrides, empty freeze). `Ctrl+Shift+R` is unbound in the Tracker: both the Shift-modified encoding and the terminal's uppercase-`R`-with-Control encoding are ignored with no action and no status. The Generator overlay's own `Ctrl+R`/`Ctrl+Shift+R` path is untouched. Documentation makes explicit that `Esc`/`Close` in the Tracker-opened overlay keeps the entered values for `Ctrl+R` rather than resetting them.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Tracker `Ctrl+R` matches only plain Control plus lowercase `r` with no Shift.
- [x] Tracker `Ctrl+Shift+R` is ignored in both terminal encodings (Control+Shift+`r`, and Control+uppercase `R` without Shift), changing nothing and setting no status.
- [x] With a retained form: explicit retained seed is used verbatim (`keep_seed: false`); blank retained seed uses the retained `keep seed` toggle (on → stored seed, off → next seed); retained overrides and freeze tokens are always included.
- [x] Without a retained form for the current pattern: no overrides, empty freeze, `keep_seed: false`, no explicit seed (existing plain behavior).
- [x] Tracker-opened overlay `Esc` and `Close` retain seed, keep seed, overrides, and freeze without regenerating; Song-page overlays still discard; `Commit regeneration` still regenerates immediately and `Preview candidate` stays dry-run.
- [x] Generator overlay `Ctrl+R`/`Ctrl+Shift+R` behavior is unchanged.
- [x] Automated app-level tests cover: `Ctrl+R` with retained explicit seed, with retained `keep seed` on and off, with retained overrides/freeze, with no retained form; both `Ctrl+Shift+R` encodings do nothing; Esc/Close retention vs Song-page discard; generator overlay shortcuts unchanged. Tests assert observable song/undo/status/frame behavior, not internals.
- [x] README (Tracker keys and Regeneration overlay sections), in-app Tracker keys and Regeneration help topics, and stale source comments describing `Ctrl+Shift+R` stored-seed reuse are updated; help text tests updated to stop advertising Tracker `Ctrl+Shift+R` and to state that Esc/Close keeps values for `Ctrl+R`.
- [x] PTY/visual check confirms `Ctrl+R` regenerates from retained overlay values and `Ctrl+Shift+R` does nothing in the Tracker.
- [x] Formatter check and full Rust test suite pass after the last edit; Python CLI suite remains unchanged and passing.
