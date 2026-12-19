# 01: Overlay baseline column

**What to build:** The Regeneration overlay (`Ctrl+E`) gains a second, read-only value column showing, for every override row, the effective parameter value that regeneration would use if that field were not overridden. The existing editable value column stays first. Seed, keep-seed, freeze, and action rows leave the second column blank. Works identically for patterns opened from the Song page, from the Tracker, and for arrangement-slot targets.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Baseline values derive from the existing regeneration baseline resolution: for a pattern with an `origin`, baseline params are the origin params and baseline rows are the origin's bass/drums rows; for an origin-less pattern, baseline params come from the song generator and rows are `Basic`/`Basic`.
- [x] The `default layout` row's baseline is the effective layout with no layout override: the stored pattern layout when present, otherwise the baseline params layout.
- [x] Baseline values use the same display formatting as editable values (library id plus name, transpose `+n`/`-n`, `on`/`off`, row labels, layout text, `-` for missing library ids).
- [x] The baseline column appears on all 12 override rows, whether the row is currently overridden or shows `unchanged`.
- [x] Seed, keep-seed, freeze, and action rows leave the baseline column blank; no misleading baseline is shown for non-parameter rows.
- [x] One aligned header line above the field rows labels the editable column `value` and the read-only column `when not overridden`, aligned with their columns; the header is outside the scrollable row list so scrolling/visibility math still shows the right rows.
- [x] The baseline column is visually secondary/dimmed; selection highlight and existing overlay editing, cycling, preview, and commit behavior are unchanged.
- [x] Arrangement-slot targets resolve their baseline from the slot's current source pattern (including the advanced pattern id/name after a shared-slot clone); a missing/stale target shows blank baselines without panicking and without changing the existing stale-target refusal behavior.
- [x] Automated app-level tests cover: origin-bearing and origin-less baselines for every override field including layout/rows, display formatting, blank rows, overridden rows still showing baseline, header presence, arrangement-slot baseline, and missing/stale target blank; tests assert rendered frame text/observable behavior only, not internal helpers.
- [x] README and in-app help (Regeneration topic) describe the read-only baseline column; help text tests are updated.
- [x] PTY/visual check of the real TUI overlay confirms the two aligned columns, header, and dimmed baseline values.
- [x] Formatter check and full Rust test suite pass after the last edit; Python CLI suite remains unchanged and passing.
