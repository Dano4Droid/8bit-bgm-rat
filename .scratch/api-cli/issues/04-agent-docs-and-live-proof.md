# 04: Agent-facing docs and the live proof

**What to build:** Every surface the agent and the composer read now teaches the CLI first and curl second. The external `bgmrat-api` skill leads with the CLI workflow (discover the path from the environment, read the song, edit, verify, reply), keeps a short curl fallback that explains how to detect a missing interpreter, and still names the history sidecar rules. The repository README's chat section and the in-app chat help topic name four environment variables and show a CLI example where they previously showed three variables and curl. One ignored live test starts the app's real API server, writes the CLI to a temporary path, runs it as a subprocess with that server's environment, and asserts a `song` read succeeds.

**Blocked by:** 02, 03.

**Status:** resolved

- [x] The installed-skill source leads with the CLI workflow, names the path variable, and keeps a curl fallback that covers an absent interpreter.
- [x] The README chat section and the in-app help topic both name four environment variables and show a CLI-first example.
- [x] The reference text, the addendum and the skill agree on the same invocation and the same variable names, with no surface still presenting curl as primary.
- [x] An ignored live test starts the real server, runs the CLI against it with the server's own environment, and passes when Python is available; the default suite is unaffected.
- [x] The operator re-copy step for the workspace skill is recorded in the feature's spec notes or ticket findings.

## Findings

Implemented in `7b5ac3c` (skill, README, help topic, live test) and
`f148806` (post-review corrections). The operator must re-copy the
updated skill from `assets/omp-skills/bgmrat-api/SKILL.md` into the
song workspace at `.omp/skills/bgmrat-api/SKILL.md` after this
feature lands; the copy is manual, as it is today. The spec's
Further Notes already record this step verbatim, so no spec edit was
needed.

Decisions:

- Skill workflow is: discover the CLI from `$BGMRAT_API_CLI`, read the
  history sidecar first, read with `song`/`pattern`/… , edit with
  `op`, re-read to verify, reply briefly. The sidecar rules (app is
  the only writer) and the confirmation-flag rules (`discard` /
  `overwrite` / `confirm`, exit 3) are preserved, as is the
  display-spelling → JSON mapping. The curl fallback stays short and
  covers interpreter detection: probe `python`, then `py -3`; never
  rely on `python3` alone (Store stub).
- The live test (`live_cli_song_read_succeeds_against_the_real_server`
  in `src/ui/api/tests/cli.rs`) uses the shared `started_app()` seam —
  the real `ApiServer` started through the app's lazy start, drain-
  pumped while the CLI subprocess runs exactly like the curl tests —
  writes `API_CLI_SOURCE` to a temp dir, and spawns the CLI with
  `endpoint.environment()` plus `BGMRAT_API_CLI`. It owns its server
  and temp files and needs no ambient endpoint variables. Explicitly
  un-ignored with no Python 3 interpreter it panics rather than
  passing vacuously (the live-omp pattern); the interpreter probe is
  the shared `python3_interpreter()` helper. Expected stdout is
  derived from the started app's known state (save-less, clean, one
  default-layout pattern): `file - (clean)`, `playback loop=…`, the
  pattern table header, `arrangement:`, `generator: seed=`.
- Help topic: `BGMRAT_API_CLI` and `python CLI` entries added (labels
  within the existing 20-char column); the `BGMRAT_API_TOKEN` needle
  is unchanged, two new needles pin the CLI entries, and the
  rendered-line-count pin moved 443 → 446 for the added wrapped
  lines (observed at width 100, not estimated).
- The ignored live-omp test's prompt now instructs the CLI
  (`python "$BGMRAT_API_CLI" op new_pattern '{"name": "LiveProbe"}'`)
  instead of curl, so no agent-facing surface teaches curl first.

Carve-outs (accepted, not fixed):

- Spec review noted the live-omp prompt rewrite exceeds the ticket's
  literal scope (the ticket names only the new ignored test). Kept:
  assignment item (d) requires no surface presenting curl as
  primary, and the prompt is an agent instruction. The original
  parenthetical also omitted the `new_pattern` payload (an omitted
  payload means `{}`, which would have created a default-named
  pattern and failed the LiveProbe assertion); fixed in `f148806`.
- Standards review's duplicated probe-order/exit-code prose across
  README, skill and help is inherent to standalone audiences; the
  help needles pin the help copy. The Rust probe duplication was
  fixed by extraction.

Reviews (skill://code-review, two axes, fixed point `936c935`):

- Standards: **incorrect as submitted** — three provable docs/test
  inaccuracies (pattern `--json` exception unstated, non-object
  payload misnamed `usage` instead of `bad_payload`, `--json`
  failure envelope unqualified) plus the prompt payload omission;
  all fixed in `f148806`. Judgement-call duplicated probe extracted.
- Spec: **minor docs fixes needed in (c), no functional items
  missing** — same three skill corrections and the prompt payload;
  all fixed in `f148806`. Bookkeeping (this Findings section) was
  the only other item.

Verification: `cargo test` 863 passed + 2 integration, 0 failed,
3 ignored (live omp, live CLI, one pre-existing); `cargo fmt
--check` clean; `cargo check --all-targets` clean, zero warnings.
Ignored live proof, run once after the final edits:
`cargo test -- --ignored live_cli_song_read_succeeds_against_the_real_server`
→ `test ui::api::tests::cli::live_cli_song_read_succeeds_against_the_real_server ... ok`
(1 passed, 0.19s). Observed CLI stdout against the real server:
`file - (clean)` / `playback loop=on range=0..0` / pattern table
`1  Pattern 1 0  default` / `arrangement: -` / `generator: seed=…`.
The live-omp test itself remains unrunnable here (needs
`BGMRAT_OMP_BIN` and a real omp); only its prompt text changed.
