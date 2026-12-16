# BGMrat API CLI — command reference

`bgmrat_api.py` is the single-file, standard-library-only Python
front-end for the BGMrat operation API. The canonical source lives in
this directory and is compiled into the app binary; each chat run
materializes a private copy and points `BGMRAT_API_CLI` at it, so the
documented invocation is:

```sh
python "$BGMRAT_API_CLI" song
```

On this machine `python` is a real Python 3 and `py -3` also works;
`python3` alone is a Store stub and is never an interpreter. The CLI
is optional at runtime: when Python is absent, the curl workflow in
the generated operation reference remains the fallback.

## Endpoint values

Each required value is the matching flag when given, else the
environment variable. Flags may appear before or after the subcommand.

| Flag | Variable | Meaning |
| --- | --- | --- |
| `--url` | `BGMRAT_API_URL` | API base URL |
| `--token` | `BGMRAT_API_TOKEN` | bearer token |
| `--cacert` | `BGMRAT_API_CACERT` | launch certificate PEM path |

`BGMRAT_API_CLI` only names the script being run; it is never
required and never resolved as an endpoint value. A required value
still missing after flags exits `2` with `missing_env`. Requests use
a fixed 15-second timeout, hostname checking, and the resolved CA
certificate; connect, TLS and timeout failures exit `2` with
`unreachable`.

## Commands

Every command calls exactly one operation. Text output is one line
per fact, aligned to the widest cell.

### `song`

Calls `get_song` and prints the saved-file binding, playback loop
and play range, the pattern table, the arrangement as an ordered id
list, and the generator summary:

```text
file anthem (dirty)
playback loop=on range=0..1
id name spans layout
1  Lead 2     default
arrangement: 1, 22
generator: seed=42 bars=8 chord=3 bass=4 drums=5
```

A save-less song (null filename) renders as `file - (clean)` or
`file - (dirty)`; the loop renders as `on`/`off`.

### `patterns`

Calls `get_song` and prints only the pattern table: `id`, `name`,
chord-span count (`spans`), and `layout` as `default` when the song's
layout applies or `override` when the pattern carries its own.

### `pattern <id> [--from A] [--to B]`

Calls `get_song` and renders the one pattern with that id: a header
with its chord-span locations, a 0-based ruler over the visible
columns, five lane rows in model order (`melody bass sub drums
reverb`), and a `timing:` line listing only the visible steps that
carry overrides (`<step> speed=<n>`, `<step> meter=<num>/<den>`,
`<step> step=<n>`, separated by `; `), or `timing: -` when none do:

```text
pattern 1 Lead | 16 steps | chord spans: 2 (loc 0, 8)
       1  2
melody .  -
bass   40 .
sub    .  24
drums  -  :1
reverb .  7
timing: -
```

(The block above is `pattern 1 --from 1 --to 2`.) `--from`/`--to`
are 0-based and inclusive, defaulting to the first and last step;
reversed or out-of-range bounds are a `usage` error (exit `2`). An
id with no matching pattern is a CLI-side `not_found: no pattern
<id>` (exit `1`). Lane cells use the display spelling below.

### `op <name> [payload|-]`

Calls any operation by name. An omitted payload means `{}`; `-`
reads the body from stdin; otherwise the argument is parsed as JSON
and must be an object. On success the operation's `result` prints as
compact JSON.

## Display spelling

Step values print in a fixed display spelling, never as raw JSON
tokens. The display-to-JSON mapping is:

- `'.' hold -> null`
- `'-' rest -> -1`
- `'<int>' pitch -> same integer`
- `':<lowerhex>' drum key -> same string (e.g. ':a')`

The display form is for reading only; it is never accepted back
verbatim. Payloads always take the JSON values on the right.

## `--json` and exit codes

Global `--json` prints the full compact envelope on success. For
`pattern` it instead prints the raw pattern object: slices apply
only to the text view. Failures print `<code>: <message>` on stderr
and exit `1` for an API verdict (`3` for `confirmation_needed`);
under `--json` an API failure prints the full failure envelope on
stdout with nothing on stderr. CLI-level failures (`usage`,
`bad_payload`, `missing_env`, `unreachable`) exit `2` and are
unaffected by `--json`, as is the CLI-side pattern `not_found`
(exit `1`).
