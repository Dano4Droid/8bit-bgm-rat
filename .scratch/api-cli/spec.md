Status: ready-for-agent

# Agent API CLI — A Python Front-End for the Operation API

## Problem Statement

The chat agent drives the BGMrat operation API with hand-written `curl` calls built from the generated reference. Every call repeats the same four ceremony steps (bearer header, content type, CA cert, base URL), the JSON envelope must be judged by eye, and the biggest pain is on the read side: `get_song` returns the entire document as one dense JSON blob, so finding a pattern id, reading one pattern's 16 steps across five lanes, or checking the arrangement costs the agent a large share of its context window. Writes are error-prone for the same reason in reverse: hand-building a 16-step, five-lane payload with `note`/`tone`/`volume`/`gate` per lane invites malformed bodies that the API rejects with `validation_failed`, and each rejection costs a round trip.

The fix is not more documentation. The agent already receives the authoritative operation reference. What it lacks is a compact, shaped way to see the song and a low-ceremony way to call any operation.

## Solution

Add a single-file, stdlib-only Python CLI under `docs/api/` that is the chat agent's preferred interface to the API:

- **Shaped reads** for the open song, patterns, a single pattern's step grid, libraries, generator, song list, playback and settings, each printing compact aligned text from exactly one API operation.
- **A generic `op` passthrough** for all 76 operations, so no operation is second-class and the CLI never re-declares the API schema.
- **A small, exact process contract**: `--json` prints the full compact envelope; failures print a code-prefixed line on stderr with distinguishable exit codes (`3` for `confirmation_needed`); a fixed request timeout; UTF-8 I/O on Windows.

The CLI source of truth lives in `docs/api/` and is compiled into the binary, so every chat run materializes a private copy in its own temp run directory and the app passes its absolute path to the child as `BGMRAT_API_CLI`. Nothing is installed, nothing is copied by the operator beyond the skill they already copy, and the curl path stays documented as the fallback when Python is absent.

## User Stories

1. As the chat agent, I want one command that shows me the open song's filename, dirty flag, playback settings, pattern table, arrangement and generator overview, so that I can orient in one read instead of parsing the whole document.
2. As the chat agent, I want the pattern table to carry ids, names, chord-span counts and layout-override flags, so that I can pick the right id before editing.
3. As the chat agent, I want the arrangement printed as an ordered list of pattern ids, so that I can reason about slot indices without decoding nested JSON.
4. As the chat agent, I want a single pattern's step grid rendered as one compact block with a step ruler and one row per lane, so that I can see the actual music I am editing.
5. As the chat agent, I want step values printed in a fixed display spelling with the display-to-JSON mapping stated in the docs, so that I know exactly what token to send back in a payload.
6. As the chat agent, I want the pattern block to show only the timing overrides that are actually set, so that reads stay short and I can tell a default tempo from an overridden one.
7. As the chat agent, I want to slice a pattern's columns with a 0-based inclusive step range, so that a wide grid costs only the columns I care about.
8. As the chat agent, I want separate commands for the song list, libraries, generator settings, playback and app settings, so that each fact family is one cheap read.
9. As the chat agent, I want every shaped read to also support `--json`, so that I can fall back to the raw result when the text view is not enough.
10. As the chat agent, I want `op <name> [payload]` to call any of the 76 operations, so that writes never depend on the CLI having a curated command.
11. As the chat agent, I want to pass a payload as a positional JSON argument or on stdin, so that small calls stay one line and large step payloads can come from a heredoc.
12. As the chat agent, I want an omitted payload to mean `{}`, so that argument-less reads and stops need no JSON at all.
13. As the chat agent, I want a successful `op` to print the operation's result as compact JSON, so that the app's own summary and returned ids reach me without a second call.
14. As the chat agent, I want `--json` to print the entire envelope on success, so that I see exactly the `ok`/`result` shape the reference teaches.
15. As the chat agent, I want failures on stderr as `code: message` with exit code `3` for `confirmation_needed`, so that I can branch on confirmation without parsing prose.
16. As the chat agent, I want a distinct exit code for environment and usage problems, so that I never confuse "the app rejected this" with "the call never reached the app".
17. As the chat agent, I want connection, TLS and timeout failures reported as `unreachable: <detail>`, so that I stop retrying a call that cannot succeed.
18. As the chat agent, I want a fixed request timeout, so that a stalled app never hangs my run.
19. As the chat agent, I want to discover the CLI's absolute path from an environment variable, so that I never reconstruct a temp path or guess at the binary's location.
20. As the chat agent, I want the per-run addendum, the generated operation reference and the `bgmrat-api` skill to lead with the CLI and keep curl as a fallback, so that every surface tells me the same primary workflow.
21. As the chat agent, I want the CLI to refuse to run with a clear message when the API environment variables are missing, so that a broken launch is obvious.
22. As a composer, I want the chat agent to spend its context on music decisions rather than JSON decoding, so that prompts go further and edits fail less often.
23. As a composer, I want the CLI to be byte-identical on every chat run, so that the agent's instructions never describe a stale version of the tool it is calling.
24. As a composer, I want the CLI embedded from a repository source file, so that the shipped tool and the documented tool cannot drift.
25. As a composer, I want a failing `cargo test` if an operation the CLI names is renamed or removed from the API, so that drift is caught at build time rather than in a chat run.
26. As a composer, I want the CLI to be optional at runtime, so that Python not being installed degrades to the existing curl workflow instead of breaking Chat.
27. As a composer, I want each run's temporary CLI copy and addendum removed together on every exit path, including failures that happen after the run directory is created, so that no temp litter accumulates.
28. As a composer, I want the fourth environment variable documented beside the other three in the README, in-app help and the generated reference, so that the API contract stays complete and consistent.
29. As a maintainer, I want the CLI's Python tests to run under `cargo test` when Python is available, so that the normal check command covers it without adding a second CI entry point.
30. As a maintainer, I want the CLI tested at its own boundary with an injected transport, so that tests are fast, hermetic and need no TLS server.
31. As a maintainer, I want a standalone command reference under `docs/api/`, so that a human who supplies the endpoint values by hand (from a running chat child) can use the same tool the agent uses.

## Implementation Decisions

### Placement, embedding and delivery

- Canonical source: a single Python module `docs/api/bgmrat_api.py`, tests in `docs/api/tests/`, a short command reference in `docs/api/README.md`. The module is self-contained (no sibling imports) so it can be materialized alone.
- The module is compiled into the binary (`include_str!`). A per-run temp **directory** replaces today's single addendum temp file: `<system temp>/bgmrat-omp-run-<pid>-<sequence>-<nanos>/` holding exactly `addendum.md` and `bgmrat_api.py`. The existing per-run sequence counter keeps names unique.
- **Ownership stays in the runner.** `OmpRunner::start` creates the directory, writes both files, and spawns the child with argv carrying `--append-system-prompt <dir>/addendum.md`, cwd `App.dir`, and an environment of `request.env` (the three `BGMRAT_API_*` pairs the endpoint supplies) plus runner-owned `BGMRAT_API_CLI` set to the materialized script's absolute path. `ApiEndpoint::environment` keeps its three pairs; the endpoint never learns a path that does not exist when it is built.
- **Cleanup is one guard.** A run-directory value removed on drop is created before any spawn work and held by the active run, so every path — normal completion, stop, quit, panic/drop, and each start failure after creation (spawn error, missing child pipes, waiter/reader/thread spawn failure) — removes the directory. No `remove_file` on the addendum survives.
- The addendum prints `$BGMRAT_API_CLI` and one worked example (`python "$BGMRAT_API_CLI" song`). The generated operation reference (`operation_reference()`) is updated in the same change: four environment names, a CLI-first example, and curl demoted to a one-paragraph fallback. Both the addendum text and the reference's own test needles change with it.
- No installation step, no `PATH` entry, no shebang assumption: the documented invocation is `python "$BGMRAT_API_CLI" …`.

### Command surface

Global options: `--url`, `--token`, `--cacert` (per-value overrides of the environment), `--json` (print the full envelope as compact single-line JSON on success), `--help`.

Every command calls exactly one operation through the module's single `call(operation, payload)` helper:

| Command | Operation | Rendered from |
| --- | --- | --- |
| `song` | `get_song` | `filename`, `dirty`, `document` |
| `patterns` | `get_song` | `document.patterns` |
| `pattern <id> [--from A] [--to B]` | `get_song` | the one pattern with that id |
| `library` | `get_library` | `library` |
| `generator` | `get_song_generator` | `generator` |
| `songs` | `list_songs` | `songs` |
| `playback` | `get_playback` | `kind`, `looping` |
| `settings` | `get_settings` | `input_octave` |
| `op <name> [payload\|-]` | the named operation | the whole `result` |

Rendered text, one line per fact, aligned to the widest cell:

- `song`: `file <name> (dirty|clean)`; a null filename (save-less open song) renders as `file -`; `playback loop=<on|off> range=<start>..<end>` from `document.playback`; the pattern table; `arrangement: <id>, <id>, …`; `generator: seed=<n> bars=<n> chord=<id> bass=<id> drums=<id>`.
- Pattern table (used by `song` and `patterns`): header `id name spans layout` then one row per pattern, `spans` = chord-span count, `layout` = `default` or `override`.
- `pattern`: header `pattern <id> <name> | <n> steps | chord spans: <count> (loc <l>, <l>…)`; a ruler line labelling every visible column with its 0-based step index; five lane rows in model order `melody bass sub drums reverb`; then one `timing:` line listing only the visible steps that carry overrides, as `<step> speed=<n>`, `<step> meter=<num>/<den>`, `<step> step=<n>`, separated by `; `, or `timing: -` when none. `--from`/`--to` are 0-based and inclusive, default `0`–`15`; `from > to` or a bound outside the pattern's step count is a `usage` error (exit `2`). An id with no matching pattern fails CLI-side as `not_found: no pattern <id>` with exit `1`, after the command's single `get_song` read and with no further API call. JSON for the pattern is the raw pattern object, with slices applied only to the text view.
- `library`: one `family (<count>)` line per family in API order (`presets chords bass drums rhythms tones instruments`), then `  <id> <name>` per item.
- `generator`: one `key = value` line per field, in the order the API returns them; `null` renders as `-`, a meter object as `num/den`, and a layout object as space-separated `sub:<bool> drums:<bool> reverb:<bool>`; no nested value is printed as raw JSON.
- `songs`: table of `name title bpm bars patterns modified`; a null timestamp renders as `-`.
- `playback`: `kind = <stopped|song|tracker|preview>` and `looping = <true|false>`.
- `settings`: `input_octave = <n>`.
- `op <name> [payload|-]`: payload omitted means `{}`; `-` reads the body from stdin; otherwise the argument is parsed as JSON. A non-object body is a usage error. On success the `result` object is printed as compact JSON (no wrapper); `--json` prints the full envelope instead.
- Text rendering uses a display spelling with a stated mapping, never raw JSON tokens: hold `.` → `null`, rest `-` → `-1`, pitch `<int>` → the same integer, drum key `:<lowerhex>` → the same string. The mapping lives in `docs/api/README.md` and in the skill; the display form is never claimed to be accepted back verbatim.
- No pitch-name translation, no box drawing, no colour, no paging.

### Process contract

- Resolved endpoint values: each of URL, token, CA certificate is the flag when given, else the matching `BGMRAT_API_*` variable. `BGMRAT_API_CLI` is never required (it only names the script being run) and is not resolved.
- CLI-level failures print `<code>: <message>` on stderr and exit `2` with these codes: `usage` (argparse usage, bad range, unknown subcommand), `bad_payload` (unparseable JSON, non-object body, unreadable stdin), `missing_env` (a required endpoint value absent after flags), `unreachable` (connect, TLS or timeout failure, and a non-JSON or non-envelope response body).
- API failures print `<code>: <message>` on stderr and exit `1`, except `confirmation_needed`, which exits `3`. The code and message come from the envelope's `error` object unchanged.
- With `--json`, a failing API call prints the full compact failure envelope on stdout and nothing on stderr; the exit code is still `3` for `confirmation_needed` and `1` otherwise. CLI-level failures are unaffected by `--json`.
- Fixed 15-second per-request timeout, no flag; a timeout is `unreachable`.
- Standard streams are reconfigured to UTF-8 at startup (stdout strict, stderr with `backslashreplace`) so non-ASCII titles never crash on the console code page.
- TLS uses the resolved CA certificate with hostname checking on (the launch certificate carries `localhost`/`127.0.0.1` SANs); there is no `-k` equivalent.

### Drift guard

- The module holds one single-line constant literal, `READ_OPS = ("get_song", "get_library", "get_song_generator", "list_songs", "get_playback", "get_settings")`, and every API call goes through the module's one `call(operation, payload)` helper. The `op` passthrough passes its operation name as a variable, never a literal.
- A Python test parses the module's AST, collects every string literal used as the first argument of `call(...)`, and asserts that set equals `READ_OPS` exactly.
- A Rust test compiles the same file into the test binary, extracts the single-line `READ_OPS` literal with a narrow text match, and asserts each name is present in `operation_names()` plus that the tuple is non-empty. The check is one-directional by construction: `READ_OPS` is a subset of the operations, never the whole set.
- No code generation, no operation manifest shipped alongside the CLI.

### Tests and docs

- Python `unittest` cases drive the real argument parser through an injected transport, asserting stdout, stderr and exit code for each command, error class and JSON mode.
- One Rust test runs the Python suite, probing interpreters in order `python` then `py -3`, accepting an interpreter only when `--version` reports a 3.x version, and skipping (passing) when none qualifies. The test asserts the suite's exit status is 0 and that it reported a non-zero number of tests, so a silently empty run cannot pass.
- The existing fake-omp spawn harness (`FAKE_SOURCE` plus its request builder) is extended: the fake dumps `BGMRAT_API_CLI` and the script's size/hash into its info file, and in hang mode also copies `bgmrat_api.py` out, so the test observes the child's env and that the materialized file exists and is byte-identical to the embedded source. The test request no longer pre-supplies a CLI pair — the runner injects it.
- The ignored live test is a Rust-side test that starts the real `ApiServer`, writes the CLI to a temp path, runs the Python CLI as a subprocess with `endpoint.environment()` plus `BGMRAT_API_CLI`, and asserts one `song` read exits 0; it needs no ambient endpoint variables and is `--ignored` like the existing live omp tests.
- The external `bgmrat-api` skill is rewritten CLI-first with a one-paragraph curl fallback (including how to detect Python's absence), and the existing skill gate is unchanged.
- README's Chat section (which currently says three environment variables and shows curl) and the in-app chat help topic are rewritten to four environment variables with a CLI-first example and a curl fallback; `docs/api/README.md` is the standalone command reference including the display-spelling mapping.

## Testing Decisions

- **External behaviour only.** The Python tests assert what a caller observes: stdout text, stderr text, exit codes. They never introspect private helpers.
- **One Python seam.** The highest seam is the CLI's own boundary: the real parser and renderers run under test, with the HTTP call replaced by an injected transport function that returns canned envelopes keyed by operation name. No TLS, no sockets, no monkey-patching of `urllib` internals, no fixed ports.
- **Rust seams reused.** The addendum builder stays a pure function tested by string assertions (extended for the CLI path and the new example, and the reference test extended for four env names and the CLI example). The runner's existing fake-omp spawn harness observes the child's environment and filesystem, so the run directory, the materialized script's bytes and `BGMRAT_API_CLI` are asserted through that seam; cleanup is asserted by the run directory disappearing after each exit path, including a start failure that occurs after the directory exists.
- **Drift seam.** `operation_names()` is the authority; the Rust drift test reads the embedded module text and compares one-directionally against `READ_OPS`, while the Python AST test keeps `READ_OPS` equal to the literals actually passed to `call(...)`.
- **Prior art.** Existing pure-module tests for the addendum and history text; the fake-omp spawn tests in the chat runner; the API's own operation-name cross-check test that pins the reference tables to dispatch.
- **Cases to cover.**
  - Reads: `song` from a canned document; the pattern table with and without layout override; `pattern` with hold/rest/pitch/drum-key values, with timing overrides set on several steps and with none, sliced and unsliced; invalid slice bounds and an unknown pattern id; `library` with all seven families and with empty families; `generator` including `preset: null`; `songs` with a null timestamp; `playback`; `settings`.
  - Passthrough: `op` with omitted payload, positional JSON, stdin, non-object JSON, and a result that is not an object.
  - Contract: `--json` success envelope; `--json` API failure envelope on stdout with empty stderr; exit `3` for `confirmation_needed`; exit `1` for other API errors; exit `2` for `usage`, `bad_payload`, `missing_env` and `unreachable`; flag override beating a wrong environment value; a required variable missing after flags.
  - Runner: the four-variable environment reaching the child; the script materialized byte-identically; the run directory removed after completion, after stop, and after a start failure.
  - Docs/build: the reference and addendum carry the CLI example and four env names; the drift test fails when a `READ_OPS` name is removed from the API (asserted by construction, not by editing the API).

## Out of Scope

- A `history` command; the sidecar stays app-written and agents read it directly.
- Endpoint discovery, persisted base URLs/tokens/certificates, or any way for a non-chat process to find a live endpoint.
- Curated write commands or a payload-building DSL for any of the 76 operations.
- Schema introspection, generated shell completion, or a plugin/extension mechanism.
- Changing the API surface, its operations, its envelopes or its error codes.
- Curl replacement: the curl path stays documented and functional.
- Non-Windows portability of the CLI, packaging to PyPI, virtualenvs, or third-party dependencies.
- Automated installation of the skill or the CLI into the song workspace.
- Any UI surface beyond the help/README/reference text edits named above.

## Further Notes

- Grilling session decisions are the source of this spec: all 21 questions were settled before writing, including the environment-only auth model, the embed-and-materialize delivery, the passthrough-only write surface, the exit-code ladder, and the UTF-8/Windows constraints. One settled mechanism was corrected during spec review for feasibility: the fourth environment variable is injected by the runner, not by `ApiEndpoint::environment`, because the run directory does not exist when the endpoint is built. The observable contract — four variables in the child's environment — is unchanged.
- Machine fact behind the "optional at runtime" decision: `python` resolves to 3.15.1 on this machine, `python3` is a Store stub, and `py -3` works. The harness and the skill's fallback paragraph must probe `python` before `py -3` and never treat `python3` alone as an interpreter.
- The operator must re-copy the updated `bgmrat-api` skill into the song workspace (`.omp/skills/bgmrat-api/SKILL.md`) after this feature lands; that copy is manual, as it is today.
- Feature slug: `api-cli`; tickets will live in `.scratch/api-cli/issues/`.
