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
is optional at runtime: when Python is absent, the curl fallback
below remains.

## Endpoint values

Each required value is the matching flag when given, else the
environment variable. Flags may appear before or after the subcommand.

| Flag | Variable | Meaning |
| --- | --- | --- |
| `--url` | `BGMRAT_API_URL` | API base URL |
| `--token` | `BGMRAT_API_TOKEN` | bearer token |
| `--cacert` | `BGMRAT_API_CACERT` | launch certificate PEM path |
| — | `BGMRAT_API_CLI` | absolute path of this script for the run |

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
and play range, the pattern table, the arrangement as ordered
`<id>:<name>` entries, and the generator summary. When the
document's `metadata.title` is a non-blank string it is appended to
the file line as ` — "<title>"`; otherwise the suffix is omitted
entirely. An arrangement entry whose id has no matching pattern, or
whose pattern name is empty, renders as `<id>:-`; an empty
arrangement renders as `arrangement: -`. When the generator's chord
id matches a chord in the document's libraries, its name follows the
id as `chord=<id> "<name>"`; otherwise the bare `chord=<id>` prints:

```text
file anthem (dirty) — "Anthem"
playback loop=on range=0..0
id name spans layout
1  Lead 2     default
arrangement: 1:Lead
generator: seed=42 bars=8 chord=3 "Am" bass=4 drums=5 speed=216
```

A save-less song (null filename) renders as `file - (clean)` or
`file - (dirty)`; the loop renders as `on`/`off`.

### `patterns`

Calls `get_song` and prints only the pattern table: `id`, `name`,
chord-span count (`spans`), and `layout` as `default` when the song's
layout applies or `override` when the pattern carries its own.

### `pattern <id> [--from A] [--to B]`

Calls `get_song` once and renders the one pattern with that id: a
header with its chord-span locations (and the decoded chord when the
API provides one), a 0-based ruler over the visible columns, five
lane rows in model order (`melody bass sub drums reverb`), a `stats:`
line, a `timing:` line, and a last `controls:` line.

The header ends with the span count and locations; when the
pattern's `chord` field is a non-null string, the API's decoded
symbol for its lowest-loc chord span is appended after two spaces as
`  chord: <symbol>`, for example
`pattern 7 E | 16 steps | chord spans: 1 (loc 0)  chord: E`. When
`chord` is null or missing (including patterns with no chord spans),
the header has no `chord:` segment.

The `timing:` line lists only the visible steps that carry timing
overrides (`<step> speed=<n>`, `<step> meter=<num>/<den>`,
`<step> step=<n>`, separated by `; `), or `timing: -` when none do.
Timing overrides never appear on `controls:`. The `controls:` line
is computed over the full pattern, regardless of `--from`/`--to`, and
lists every explicit non-null `tone`, `volume` or `gate` value on a
lane cell as `<lane> step <step-number> <control>=<value> ...`. There
is one item per lane-step cell with at least one such control; lanes
are in canonical order (`melody`, `bass`, `sub`, `drums`, `reverb`),
steps ascend within a lane, controls are in `tone`, `volume`, `gate`
order, and items are joined by `; `. An explicitly present value
equal to a lane default is still listed; absent or null keys are
omitted. With no such controls the line is `controls: -`. Example:
`controls: melody step 14 tone=11 volume=6; bass step 0 gate=8`.

The `stats:` line is computed over the full pattern, not the visible
`--from`/`--to` slice: per lane, in model order and separated by
`; `, it counts onsets (notes that are neither a hold nor a rest;
integer pitches and drum strings both count) and, for integer
pitches, the pitch range -- `pitch <n>` when every pitch is the same,
`pitches <min>-<max>` when they differ. A lane with no onsets renders
as `<lane> empty`:

```text
pattern 1 Lead | 16 steps | chord spans: 2 (loc 0, 8)  chord: C
       1  2
melody .  -
bass   40 .
sub    .  24
drums  -  :1
reverb .  7
stats: melody 1 onset pitch 36; bass 1 onset pitch 40; sub 1 onset pitch 24; drums 2 onsets; reverb 2 onsets pitches 7-12
timing: -
controls: melody step 14 tone=11 volume=6; bass step 0 gate=8
```

(The block above is `pattern 1 --from 1 --to 2`.)
`--from`/`--to` are 0-based and inclusive, defaulting to the first and
last step; reversed or out-of-range bounds are a `usage` error (exit
`2`). An id with no matching pattern is a CLI-side `not_found: no
pattern <id>` (exit `1`). `--json` prints the raw pattern object from
`get_song`, now including its API-only `chord` field (slices apply
only to the text view). Lane cells use the display spelling below.

### `library [<family> [<id>]]`

Calls `get_library` (exactly once per invocation). Bare `library`
prints one `family (<count>)` line per family in API order
(`presets chords bass drums rhythms tones instruments`), then a
two-space-indented `<id> <name>` line per item. An empty family shows a
zero count and no rows:

```text
presets (2)
  0 Preset 1
  2 Preset 2
chords (0)
bass (1)
  4 Bass A
```

`library <family>` prints only that family, in the same form; an
unknown family is a `usage` error (exit `2`) and makes no API call.
`library <family> <id>` prints the family header (its count is the
family's total, not the filtered row count) plus the one matching
`<id> <name>` row. For `chords` only, the id instead shows the chord's
entry detail: a `<id> <name>  bars=<n>` header, then one
two-space-indented line per entry. A notes entry renders as
`loc <loc> <symbol> <mask>` with the Rust-decoded chord symbol (`C`,
`Am`, `Dm7`, ..., sharp-spelled) and `-` for the symbol when the API
supplies no non-null string, or `-` for a missing mask. A repeat entry
renders as `loc <loc> repeat -> entry <target>`, followed by
` (<symbol>)` only when the API supplies a non-null string for that
repeat entry; the Rust side resolves repeat chains to the target mask
and its base, and a missing or null symbol omits the parenthetical. An
entry with neither `notes` nor `repeat` and no symbol renders as
`loc <loc> - -`:

```text
24 Custom: Am-C-Dm-F-Am-G-Dm-E  bars=8
  loc 0 Am 109039090209
  loc 16 repeat -> entry 0 (Am)
  loc 32 Dm 902091090309
```

The CLI performs no mask parsing or chord decoding of its own: both
symbols come from the API's `get_library` entry `symbol` field, so
`library ... --json` prints the envelope carrying those `symbol`s as
well. Use `op get_library` for the raw entries. An id with no matching
item is a CLI-side `not_found: no <family> <id>` (exit `1`), reported
on stderr even under `--json`.

### `generator`

Calls `get_song_generator` and prints one `key = value` line per
field, in the order the API returns them. `null` renders as `-`
(a `preset` of `-` means no preset was last applied), booleans as
`true`/`false`, a meter object as `num/den`, and a layout object as
space-separated `sub:<bool> drums:<bool> reverb:<bool>`. The `speed`
line carries the result's top-level `bpm` as a `(NNN BPM)` suffix
when the API provides it, e.g. `speed = 240 (120 BPM)`. No nested
value is printed as raw JSON:

```text
preset = -
seed = 123456789
share_identical = true
meter = 4/4
layout = sub:true drums:true reverb:false
```

Song duration is deliberately not a shaped read here (the `song`
view stays one call): use the passthrough — `op get_song_duration`
reports the compiled play-range length (`estimated_seconds`) beside
the song-default tempo figures (`bpm`, `speed`, `meter`, `step`,
`seconds_per_bar`).

### `songs`

Calls `list_songs` and prints the song table: `name`, `title`,
`bpm`, `bars`, `patterns` and `modified` (the file's
`modified_unix_seconds`), aligned to the widest cell in each
column. A null timestamp renders as `-`, as does a null `bpm`
(an unreadable song file):

```text
name   title      bpm bars patterns modified
anthem Anthem     140 16   4        1790000000
draft  Draft Song -   0    0        -
```

### `playback`

Calls `get_playback` and prints `kind = <stopped|song|tracker|
preview>` and `looping = <true|false>`. With no song open the API
returns a null looping flag, rendered as `looping = -`:

```text
kind = song
looping = true
```

### `settings`

Calls `get_settings` and prints the persisted input octave:

```text
input_octave = 2
```

### `op <name> [payload|-] [--file <path>]`

Calls any operation by name. An omitted payload means `{}`; `-`
reads the body from stdin; otherwise the argument is parsed as JSON
and must be an object. `--file <path>` instead reads the JSON object
payload from `<path>`; it cannot be combined with a positional
payload (including `-`) — that combination is a `usage` error (exit
`2`). All three forms share the same validation: a missing or
unreadable file, invalid JSON, and non-object payloads are
`bad_payload` (exit `2`) and never reach the API. On success the
operation's `result` prints as compact JSON.

With `payload.json` containing `{"pattern_id": 1, "name": "Lead"}`:

```sh
python "$BGMRAT_API_CLI" op rename_pattern --file payload.json
```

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
only to the text view.

| Exit | Meaning |
| --- | --- |
| `0` | success: stdout holds the rendered text (or the `--json` envelope) |
| `1` | the API judged and rejected the call: `<code>: <message>` on stderr; under `--json` the full failure envelope on stdout, nothing on stderr |
| `2` | the call never reached an API verdict: `usage`, `bad_payload`, `missing_env` or `unreachable` on stderr; `--json` does not change these |
| `3` | `confirmation_needed`: an API failure that needs a confirm flag; stderr/stdout as for exit `1` |

The CLI-side pattern `not_found` (exit `1`) is the one exception to
the ladder above: it is detected by the CLI after its single
`get_song` read and reports on stderr even under `--json`.

## Curl fallback

The CLI is optional at runtime. When Python is absent (probe
`python`, then `py -3`; `python3` alone is a Store stub, never an
interpreter), call any operation directly with curl against the
same endpoint values, and judge the JSON envelope yourself:

```sh
curl --cacert "$BGMRAT_API_CACERT" \
  -H "Authorization: Bearer $BGMRAT_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data-binary '{}' \
  "$BGMRAT_API_URL/op/list_songs"
```

This is the same one-request-per-operation shape the generated
operation reference documents for the agent; the exit-code ladder
above belongs to the CLI only.
