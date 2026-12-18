"""BGMrat operation API CLI: the chat agent's front-end to the localhost API.

Canonical source lives in ``docs/api/``, is compiled into the app binary,
and is materialized per chat run with ``BGMRAT_API_CLI`` pointing at the
copy. Invoke as ``python "$BGMRAT_API_CLI" ...`` (no shebang/PATH assumption).

Transport seam: ``transport(endpoint, operation, payload) -> envelope``
(production: ``_https_transport``, HTTPS POST trusting the launch cert,
hostname checked, 15s timeout). HTTP error statuses still carry an
envelope to judge; a body-read reset on an HTTP error retries the same
request once with ``Connection: close`` before judging the retry's body.
Connect/TLS/timeout and non-JSON/non-envelope bodies are ``unreachable``.
Success prints compact JSON; API failures print ``code: message`` on
stderr (exit 1, or 3 for ``confirmation_needed``); CLI-level failures
(``usage``/``bad_payload``/``missing_env``/``unreachable``) exit 2 and
ignore ``--json``. ``--json`` prints the full envelope on success and on
API failure (stdout, nothing on stderr); ``pattern`` is the one
exception, printing its raw pattern object.

This module is deliberately one self-contained file (materialized
alone per chat run), so it carries an explicit exception to the
400-line ceiling and the wave-2 600-line ceiling; it grows with the
CLI's read surfaces and transport fixes.
"""

import argparse
import http.client
import json
import os
import ssl
import sys
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass

# Every operation named by a literal ``call("...", ...)`` here. The op
# passthrough uses a variable, so this list stays read-only; the
# Python AST + Rust drift tests pin it against the API's operations.
READ_OPS = ("get_song", "get_library", "get_song_generator", "list_songs", "get_playback", "get_settings")

REQUEST_TIMEOUT_SECONDS = 15

ENV_URL = "BGMRAT_API_URL"
ENV_TOKEN = "BGMRAT_API_TOKEN"
ENV_CACERT = "BGMRAT_API_CACERT"

_CLI_FAILURE_CODES = {"usage", "bad_payload", "missing_env", "unreachable"}


def _exit_code_for(code):
    if code == "confirmation_needed":
        return 3
    if code in _CLI_FAILURE_CODES:
        return 2
    return 1


class CliFailure(Exception):
    """A failure detected by the CLI itself (never reached the API verdict)."""

    def __init__(self, code, message, exit_code=None):
        super().__init__(message)
        self.code = code
        self.message = message
        self.exit_code = _exit_code_for(code) if exit_code is None else exit_code


class ApiFailure(Exception):
    """An ``ok: false`` envelope: the API judged and rejected the call."""

    def __init__(self, envelope):
        error = envelope["error"]
        super().__init__(error["message"])
        self.envelope = envelope
        self.code = error["code"]
        self.message = error["message"]
        # API verdicts exit 1 (3 for confirmation) whatever the code spells.
        self.exit_code = 3 if self.code == "confirmation_needed" else 1


@dataclass(frozen=True)
class Endpoint:
    url: str
    token: str
    cacert: str


def resolve_endpoint(*, url=None, token=None, cacert=None, env=None):
    """Flag value wins, else the matching ``BGMRAT_API_*`` variable."""
    env = os.environ if env is None else env
    resolved = {
        ENV_URL: url or env.get(ENV_URL),
        ENV_TOKEN: token or env.get(ENV_TOKEN),
        ENV_CACERT: cacert or env.get(ENV_CACERT),
    }
    missing = [name for name, value in resolved.items() if not value]
    if missing:
        raise CliFailure(
            "missing_env",
            f"missing required endpoint value(s): {', '.join(missing)} "
            "(set the variable(s) or pass --url/--token/--cacert)",
        )
    return Endpoint(resolved[ENV_URL], resolved[ENV_TOKEN], resolved[ENV_CACERT])


def _validate_envelope(value):
    """Shape-check an envelope; anything else is an unreachable verdict."""
    if not isinstance(value, dict) or not isinstance(value.get("ok"), bool):
        raise CliFailure("unreachable", "response is not a JSON envelope")
    if value["ok"]:
        if "result" not in value:
            raise CliFailure("unreachable", "response envelope has no result")
    else:
        error = value.get("error")
        if (
            not isinstance(error, dict)
            or not isinstance(error.get("code"), str)
            or not isinstance(error.get("message"), str)
        ):
            raise CliFailure("unreachable", "failure envelope has no error code/message")
    return value


def _parse_envelope_bytes(raw):
    try:
        parsed = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError) as error:
        raise CliFailure("unreachable", f"response is not JSON: {error}") from error
    return _validate_envelope(parsed)


def _post_request(url, body, token, *, connection_close=False):
    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "Accept": "application/json",
    }
    if connection_close:
        headers["Connection"] = "close"
    return urllib.request.Request(url, data=body, method="POST", headers=headers)


def _read_http_error_body(error):
    """Read an HTTP error reply's body, closing it even on a read reset."""
    with error:
        return error.read()


def _https_transport(endpoint, operation, payload):
    url = endpoint.url.rstrip("/") + "/op/" + urllib.parse.quote(operation, safe="")
    body = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    request = _post_request(url, body, endpoint.token)
    try:
        # A cafile context verifies against the launch cert, hostname on.
        context = ssl.create_default_context(cafile=endpoint.cacert)
    except (OSError, ssl.SSLError, ValueError) as error:
        raise CliFailure(
            "unreachable", f"could not load CA certificate {endpoint.cacert}: {error}"
        ) from error
    try:
        with urllib.request.urlopen(
            request, context=context, timeout=REQUEST_TIMEOUT_SECONDS
        ) as response:
            raw = response.read()
    except urllib.error.HTTPError as error:
        # 4xx/5xx replies still carry the envelope the caller must judge.
        try:
            raw = _read_http_error_body(error)
        except (OSError, http.client.HTTPException):
            # A reset while reading an error body (e.g. WinError 10054 on a
            # 404 with Connection: close) loses the envelope; retry the same
            # request once on a fresh connection that asks the server to close.
            retry = _post_request(url, body, endpoint.token, connection_close=True)
            try:
                try:
                    with urllib.request.urlopen(
                        retry, context=context, timeout=REQUEST_TIMEOUT_SECONDS
                    ) as retry_response:
                        raw = retry_response.read()
                except urllib.error.HTTPError as retry_error:
                    raw = _read_http_error_body(retry_error)
            except (
                urllib.error.URLError,
                http.client.HTTPException,
                OSError,
                TimeoutError,
            ) as final_error:
                raise CliFailure("unreachable", f"{final_error}") from final_error
    except (urllib.error.URLError, http.client.HTTPException, OSError, TimeoutError) as error:
        raise CliFailure("unreachable", f"{error}") from error
    return _parse_envelope_bytes(raw)


def call(operation, payload, *, endpoint=None, transport=None):
    """Call one operation through the transport; return its envelope.

    Raises ``ApiFailure`` for an ``ok: false`` envelope and
    ``CliFailure("unreachable", ...)`` when no valid envelope comes
    back. Every command goes through this one helper.
    """
    resolved = endpoint if endpoint is not None else resolve_endpoint()
    send = transport if transport is not None else _https_transport
    try:
        envelope = send(resolved, operation, payload)
    except (CliFailure, ApiFailure):
        raise
    except (OSError, TimeoutError, ValueError, http.client.HTTPException) as error:
        # ValueError/HTTPException: malformed URLs / garbled HTTP replies.
        raise CliFailure("unreachable", f"{error}") from error
    envelope = _validate_envelope(envelope)
    if not envelope["ok"]:
        raise ApiFailure(envelope)
    return envelope


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        raise CliFailure("usage", message)


def _add_global_options(parser, *, suppress_defaults):
    # Subcommand copies use SUPPRESS so a pre-subcommand flag survives.
    default = argparse.SUPPRESS if suppress_defaults else None
    parser.add_argument(
        "--url", default=default, metavar="URL",
        help="API base URL (overrides $BGMRAT_API_URL)",
    )
    parser.add_argument(
        "--token", default=default, metavar="TOKEN",
        help="bearer token (overrides $BGMRAT_API_TOKEN)",
    )
    parser.add_argument(
        "--cacert", default=default, metavar="PATH",
        help="launch certificate PEM path (overrides $BGMRAT_API_CACERT)",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        default=argparse.SUPPRESS if suppress_defaults else False,
        help="print the full envelope on success (pattern: raw pattern object) and on API failure",
    )


def build_parser():
    parser = _Parser(
        prog="bgmrat_api",
        description="BGMrat operation API CLI (see docs/api/README.md).",
        epilog=(
            "Pattern display spelling (display -> JSON): '.' hold -> null; "
            "'-' rest -> -1; '<int>' pitch -> same integer; "
            "':<lowerhex>' drum key -> same string (e.g. ':a'). "
            "The display form is for reading; payloads take JSON values."
        ),
    )
    _add_global_options(parser, suppress_defaults=False)
    subcommands = parser.add_subparsers(dest="command", required=True, parser_class=_Parser)
    for name, help_text in (
        ("song", "show the open song: file, playback, patterns, arrangement"),
        ("patterns", "show the pattern table alone"),
        ("generator", "show the song generator fields as key = value lines"),
        ("songs", "show the song table: name title bpm bars patterns modified"),
        ("playback", "show transport kind and looping"),
        ("settings", "show app settings (input octave)"),
    ):
        sub = subcommands.add_parser(name, help=help_text)
        _add_global_options(sub, suppress_defaults=True)
    library = subcommands.add_parser(
        "library",
        help="show the library: library [family] [id] (chords <id> shows chord detail)",
        description=(
            "Show the library families with counts and id/name rows. "
            "'library <family>' shows one family; 'library <family> <id>' "
            "shows one item, and for chords its entry detail."
        ),
    )
    _add_global_options(library, suppress_defaults=True)
    library.add_argument(
        "family",
        nargs="?",
        choices=_LIBRARY_FAMILIES,
        help="library family (default: all families)",
    )
    library.add_argument(
        "id",
        nargs="?",
        type=int,
        metavar="ID",
        help="item id within family; for chords, shows chord detail",
    )
    pattern = subcommands.add_parser(
        "pattern",
        help="show one pattern: pattern <id> [--from A] [--to B]",
        description=(
            "One pattern's step grid. Display spelling: '.' hold (JSON null), "
            "'-' rest (JSON -1), '<int>' pitch, ':<lowerhex>' drum key."
        ),
    )
    _add_global_options(pattern, suppress_defaults=True)
    pattern.add_argument("pattern_id", type=int, metavar="ID", help="pattern id")
    pattern.add_argument(
        "--from",
        dest="from_step",
        type=int,
        default=None,
        metavar="A",
        help="first visible step, 0-based inclusive (default 0)",
    )
    pattern.add_argument(
        "--to",
        dest="to_step",
        type=int,
        default=None,
        metavar="B",
        help="last visible step, 0-based inclusive (default: last step)",
    )
    op = subcommands.add_parser(
        "op",
        help="call any operation: op <name> [payload|-] or op <name> --file <path>",
    )
    _add_global_options(op, suppress_defaults=True)
    op.add_argument("name", help="operation name, e.g. get_song")
    op.add_argument(
        "payload",
        nargs="?",
        help='JSON object payload; "-" reads stdin; omitted means {}; cannot combine with --file',
    )
    op.add_argument(
        "--file",
        dest="payload_file",
        metavar="PATH",
        default=None,
        help="read JSON object payload from PATH; cannot combine with a positional payload",
    )
    return parser


def _song_document(result):
    """Document of a get_song result, or unreachable when misshapen."""
    document = result.get("document") if isinstance(result, dict) else None
    patterns = document.get("patterns") if isinstance(document, dict) else None
    if not isinstance(patterns, list) or not all(
        isinstance(pattern, dict) for pattern in patterns
    ):
        raise CliFailure("unreachable", "get_song result is not a song document")
    return document


def _table_lines(header, rows):
    """Header plus rows, every column but the last padded to its widest cell."""
    all_rows = [header, *rows]
    widths = [
        max(len(row[i]) for row in all_rows) for i in range(len(header) - 1)
    ]
    return [
        " ".join(
            row[i].ljust(widths[i]) if i < len(widths) else row[i]
            for i in range(len(header))
        )
        for row in all_rows
    ]


def _pattern_table_lines(patterns):
    rows = []
    for pattern in patterns:
        rows.append(
            [
                str(pattern.get("id")),
                str(pattern.get("name", "")),
                str(len(pattern.get("chord_spans", []))),
                "override" if pattern.get("layout") is not None else "default",
            ]
        )
    return _table_lines(["id", "name", "spans", "layout"], rows)


def _song_lines(result):
    document = result["document"]
    playback = document.get("playback") or {}
    generator = document.get("generator") or {}
    arrangement = document.get("arrangement") or []
    patterns = document.get("patterns") or []
    metadata = document.get("metadata") or {}
    title = metadata.get("title") if isinstance(metadata, dict) else None
    file_line = (
        f"file {result.get('filename') or '-'} "
        f"({'dirty' if result.get('dirty') else 'clean'})"
    )
    if isinstance(title, str) and title.strip():
        file_line += f' — "{title}"'
    lines = [
        file_line,
        f"playback loop={'on' if playback.get('loop') else 'off'} "
        f"range={playback.get('play_start', 0)}..{playback.get('play_end', 0)}",
    ]
    lines += _pattern_table_lines(patterns)
    pattern_names = {
        pattern.get("id"): pattern.get("name")
        for pattern in patterns
        if isinstance(pattern, dict)
    }
    lines.append(
        "arrangement: "
        + (
            ", ".join(
                f"{i}:{pattern_names.get(i) or '-'}" for i in arrangement
            )
            or "-"
        )
    )
    chord_id = generator.get("chord")
    chord_name = None
    if chord_id is not None:
        libraries = document.get("libraries") or {}
        chords = (libraries.get("chords") or []) if isinstance(libraries, dict) else []
        for chord in chords or []:
            if isinstance(chord, dict) and chord.get("id") == chord_id:
                chord_name = chord.get("name") or None
                break
    chord_text = f"{chord_id} \"{chord_name}\"" if chord_name else str(chord_id)
    lines.append(
        f"generator: seed={generator.get('seed')} bars={generator.get('bars')} "
        f"chord={chord_text} bass={generator.get('bass')} "
        f"drums={generator.get('drums')} speed={generator.get('speed')}"
    )
    return lines


_LANES = ("melody", "bass", "sub", "drums", "reverb")


def _display_cell(note):
    if note is None:
        return "."
    if isinstance(note, str):
        return note
    return "-" if note == -1 else str(note)


def _slice_bounds(from_step, to_step, step_count):
    start = 0 if from_step is None else from_step
    end = step_count - 1 if to_step is None else to_step
    if start < 0 or end < start or end >= step_count:
        raise CliFailure(
            "usage",
            f"invalid step range {start}..{end} for a {step_count}-step pattern",
        )
    return start, end


def _pattern_stats_line(steps):
    parts = []
    for lane in _LANES:
        notes = [(step.get(lane) or {}).get("note") for step in steps]
        onsets = [note for note in notes if note is not None and note != -1]
        if not onsets:
            parts.append(f"{lane} empty")
            continue
        pitches = [
            note
            for note in onsets
            if isinstance(note, int) and not isinstance(note, bool) and note >= 0
        ]
        part = f"{lane} {len(onsets)} onset" + ("" if len(onsets) == 1 else "s")
        if pitches:
            low, high = min(pitches), max(pitches)
            part += f" pitch {low}" if low == high else f" pitches {low}-{high}"
        parts.append(part)
    return "stats: " + "; ".join(parts)


def _pattern_controls_line(steps):
    items = []
    for lane in _LANES:
        for step_number, step in enumerate(steps):
            cell = step.get(lane) or {}
            controls = []
            for control in ("tone", "volume", "gate"):
                value = cell.get(control)
                if value is not None:
                    controls.append(f"{control}={value}")
            if controls:
                items.append(
                    f"{lane} step {step_number} " + " ".join(controls)
                )
    return "controls: " + ("; ".join(items) or "-")


def _pattern_lines(pattern, start, end):
    steps = pattern.get("steps", [])
    spans = pattern.get("chord_spans", [])
    locs = ", ".join(str(span.get("loc")) for span in spans) or "-"
    header = (
        f"pattern {pattern.get('id')} {pattern.get('name', '')} | "
        f"{len(steps)} steps | chord spans: {len(spans)} (loc {locs})"
    )
    chord = pattern.get("chord")
    if isinstance(chord, str):
        header += f"  chord: {chord}"
    lines = [header]
    visible = list(range(start, end + 1))
    cells = {
        lane: [
            _display_cell((steps[i].get(lane) or {}).get("note")) for i in visible
        ]
        for lane in _LANES
    }
    widths = [
        max([len(str(i))] + [len(cells[lane][j]) for lane in _LANES])
        for j, i in enumerate(visible)
    ]
    label_width = max(len(lane) for lane in _LANES)
    ruler = " ".join(str(i).ljust(w) for i, w in zip(visible, widths))
    lines.append(" " * (label_width + 1) + ruler.rstrip())
    for lane in _LANES:
        row = " ".join(cell.ljust(w) for cell, w in zip(cells[lane], widths))
        lines.append(f"{lane.ljust(label_width)} {row}".rstrip())
    lines.append(_pattern_stats_line(steps))
    timing = []
    for i in visible:
        step = steps[i]
        if step.get("speed") is not None:
            timing.append(f"{i} speed={step['speed']}")
        meter = step.get("meter")
        if meter is not None:
            timing.append(f"{i} meter={meter.get('num')}/{meter.get('den')}")
        if step.get("step") is not None:
            timing.append(f"{i} step={step['step']}")
    lines.append("timing: " + ("; ".join(timing) or "-"))
    lines.append(_pattern_controls_line(steps))
    return lines


_LIBRARY_FAMILIES = (
    "presets",
    "chords",
    "bass",
    "drums",
    "rhythms",
    "tones",
    "instruments",
)


def _bool_text(value):
    """Lowercase JSON spelling of a boolean; a missing value is ``-``."""
    if value is None:
        return "-"
    return "true" if value else "false"


def _dash_if_none(value):
    return "-" if value is None else str(value)


def _chord_lines(chord):
    entries = chord.get("entries") or []
    lines = [
        f"{chord.get('id')} {chord.get('name', '')}  "
        f"bars={_dash_if_none(chord.get('bars'))}"
    ]
    for entry in entries:
        loc = _dash_if_none(entry.get("loc"))
        symbol = entry.get("symbol")
        symbol_text = symbol if isinstance(symbol, str) else "-"
        repeat = entry.get("repeat")
        if repeat is not None:
            line = f"  loc {loc} repeat -> entry {repeat}"
            if isinstance(symbol, str):
                line += f" ({symbol})"
            lines.append(line)
        else:
            mask = entry.get("notes")
            lines.append(f"  loc {loc} {symbol_text} {mask if mask else '-'}")
    return lines


def _library_lines(result, family=None, item_id=None):
    library = result["library"]
    if family is not None and item_id is not None:
        items = library.get(family) or []
        item = next(
            (entry for entry in items if entry.get("id") == item_id), None
        )
        if item is None:
            raise CliFailure("not_found", f"no {family} {item_id}")
        if family == "chords":
            return _chord_lines(item)
        return [
            f"{family} ({len(items)})",
            f"  {item.get('id')} {item.get('name', '')}",
        ]
    lines = []
    for current_family in (family,) if family is not None else _LIBRARY_FAMILIES:
        items = library.get(current_family) or []
        lines.append(f"{current_family} ({len(items)})")
        for item in items:
            lines.append(f"  {item.get('id')} {item.get('name', '')}")
    return lines


def _generator_value(value):
    if value is None:
        return "-"
    if isinstance(value, bool):
        return _bool_text(value)
    if isinstance(value, dict):
        # The only nested generator values are meter and layout; shape
        # is what selects the rendering, never raw JSON.
        if "num" in value and "den" in value:
            return f"{value['num']}/{value['den']}"
        if {"sub", "drums", "reverb"} <= value.keys():
            return " ".join(
                f"{lane}:{_bool_text(value[lane])}"
                for lane in ("sub", "drums", "reverb")
            )
        raise CliFailure("unreachable", "generator field has an unsupported nested value")
    return str(value)


def _generator_lines(result):
    generator = result["generator"]
    bpm = result.get("bpm")
    lines = []
    for key, value in generator.items():
        text = _generator_value(value)
        if key == "speed" and bpm is not None:
            text = f"{text} ({bpm} BPM)"
        lines.append(f"{key} = {text}")
    return lines


def _songs_lines(result):
    rows = [
        [
            _dash_if_none(row.get("name")),
            _dash_if_none(row.get("title")),
            _dash_if_none(row.get("bpm")),
            _dash_if_none(row.get("bars")),
            _dash_if_none(row.get("patterns")),
            _dash_if_none(row.get("modified_unix_seconds")),
        ]
        for row in result["songs"]
    ]
    return _table_lines(
        ["name", "title", "bpm", "bars", "patterns", "modified"], rows
    )


def _playback_lines(result):
    return [
        f"kind = {result['kind']}",
        f"looping = {_bool_text(result['looping'])}",
    ]


def _settings_lines(result):
    return [f"input_octave = {result['input_octave']}"]


def _parse_payload(raw, stdin, file_path=None):
    if raw is not None and file_path is not None:
        raise CliFailure(
            "usage", "--file cannot be combined with a positional payload"
        )
    if file_path is not None:
        try:
            with open(file_path, encoding="utf-8") as handle:
                text = handle.read()
        except (OSError, UnicodeDecodeError, ValueError) as error:
            raise CliFailure(
                "bad_payload", f"could not read payload from {file_path}: {error}"
            ) from error
    elif raw is None:
        return {}
    elif raw == "-":
        try:
            text = stdin if isinstance(stdin, str) else stdin.read()
        except (AttributeError, OSError, UnicodeDecodeError, ValueError) as error:
            raise CliFailure("bad_payload", f"could not read payload from stdin: {error}") from error
    else:
        text = raw
    try:
        parsed = json.loads(text)
    except ValueError as error:
        raise CliFailure("bad_payload", f"payload is not valid JSON: {error}") from error
    if not isinstance(parsed, dict):
        raise CliFailure("bad_payload", "payload must be a JSON object")
    return parsed


def _compact(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


# Operation behind each read subcommand. The op passthrough uses its
# positional name instead, so these stay the CLI's literal read set that
# READ_OPS pins (see the AST drift test).
_READ_OPERATION_BY_COMMAND = {
    "song": "get_song",
    "patterns": "get_song",
    "pattern": "get_song",
    "library": "get_library",
    "generator": "get_song_generator",
    "songs": "list_songs",
    "playback": "get_playback",
    "settings": "get_settings",
}


def _run_operation(
    operation,
    payload,
    *,
    args,
    env,
    transport,
    json_mode,
    out,
    render=None,
    render_json=None,
    malformed=None,
    validate_before_json=False,
):
    """Resolve the endpoint, call one operation, and print its outcome.

    With no renderer (``op``) the result prints as compact JSON, or the
    full envelope under ``--json``. Otherwise the renderer's text prints
    and ``--json`` prints the full envelope, unless ``render_json`` handles
    a raw-object exception. Rendering errors convert to ``unreachable``;
    ``validate_before_json`` renders (and validates) before ``--json``
    prints the envelope.
    """
    endpoint = resolve_endpoint(
        url=args.url, token=args.token, cacert=args.cacert, env=env
    )
    envelope = call(operation, payload, endpoint=endpoint, transport=transport)
    if render is None:
        print(_compact(envelope if json_mode else envelope["result"]), file=out)
        return 0
    if json_mode and not validate_before_json and render_json is None:
        print(_compact(envelope), file=out)
        return 0
    result = envelope["result"]
    try:
        if json_mode and render_json is not None:
            text = render_json(result)
        else:
            text = render(result)
    except (AttributeError, KeyError, TypeError) as error:
        raise CliFailure("unreachable", f"{malformed}: {error}") from error
    if json_mode and render_json is None:
        print(_compact(envelope), file=out)
        return 0
    print(text, file=out)
    return 0


def _pattern_by_id(document, pattern_id):
    pattern = next(
        (
            item
            for item in document["patterns"]
            if item.get("id") == pattern_id
        ),
        None,
    )
    if pattern is None:
        raise CliFailure("not_found", f"no pattern {pattern_id}")
    return pattern


def _reconfigure_stdio():
    # Windows consoles use a local code page; names/titles are UTF-8.
    # stderr backslashreplace keeps diagnostics from crashing there.
    for stream, errors in (
        (sys.stdout, "strict"),
        (sys.stderr, "backslashreplace"),
        (sys.stdin, "strict"),
    ):
        try:
            stream.reconfigure(encoding="utf-8", errors=errors)
        except (AttributeError, OSError, ValueError):
            pass


def main(argv=None, *, transport=None, env=None, stdin=None):
    """Run the CLI; return the process exit code."""
    _reconfigure_stdio()
    out, err = sys.stdout, sys.stderr
    in_stream = sys.stdin if stdin is None else stdin
    json_mode = False
    try:
        parser = build_parser()
        try:
            args = parser.parse_args(argv)
        except SystemExit as exit_:
            # --help (argparse prints it and exits 0 itself).
            return exit_.code if isinstance(exit_.code, int) else 2
        json_mode = bool(args.json)
        if args.command == "op":
            # Payload parsing precedes endpoint resolution here so a bad
            # payload reports bad_payload even when the endpoint is missing.
            payload = _parse_payload(args.payload, in_stream, file_path=args.payload_file)
            return _run_operation(
                args.name,
                payload,
                args=args,
                env=env,
                transport=transport,
                json_mode=json_mode,
                out=out,
            )
        if args.command in ("song", "patterns", "pattern"):
            command = args.command

            def render_song(result):
                document = _song_document(result)
                if command == "song":
                    return "\n".join(_song_lines(result))
                if command == "patterns":
                    return "\n".join(_pattern_table_lines(document["patterns"]))
                pattern = _pattern_by_id(document, args.pattern_id)
                start, end = _slice_bounds(
                    args.from_step,
                    args.to_step,
                    len(pattern.get("steps", [])),
                )
                return "\n".join(_pattern_lines(pattern, start, end))

            def render_pattern_json(result):
                # The raw pattern exception keeps slice-range validation
                # ahead of the JSON print, matching the text path.
                document = _song_document(result)
                pattern = _pattern_by_id(document, args.pattern_id)
                _slice_bounds(
                    args.from_step,
                    args.to_step,
                    len(pattern.get("steps", [])),
                )
                return _compact(pattern)

            return _run_operation(
                _READ_OPERATION_BY_COMMAND[command],
                {},
                args=args,
                env=env,
                transport=transport,
                json_mode=json_mode,
                out=out,
                render=render_song,
                render_json=render_pattern_json if command == "pattern" else None,
                malformed="get_song result is not a song document",
            )
        if args.command == "library":
            return _run_operation(
                _READ_OPERATION_BY_COMMAND["library"],
                {},
                args=args,
                env=env,
                transport=transport,
                json_mode=json_mode,
                out=out,
                # Rendering validates the family/id selection (an unknown id
                # is a CLI-side not_found) before the --json envelope print,
                # so `library chords 99 --json` exits 1 instead of printing
                # the successful envelope.
                render=lambda result: "\n".join(
                    _library_lines(result, args.family, args.id)
                ),
                malformed="library result is malformed",
                validate_before_json=True,
            )
        if args.command in ("generator", "songs", "playback", "settings"):
            command = args.command
            renderers = {
                "generator": _generator_lines,
                "songs": _songs_lines,
                "playback": _playback_lines,
                "settings": _settings_lines,
            }
            return _run_operation(
                _READ_OPERATION_BY_COMMAND[command],
                {},
                args=args,
                env=env,
                transport=transport,
                json_mode=json_mode,
                out=out,
                render=lambda result: "\n".join(renderers[command](result)),
                malformed=f"{command} result is malformed",
            )
        raise CliFailure("usage", f"unknown subcommand: {args.command}")
    except ApiFailure as failure:
        if json_mode:
            print(_compact(failure.envelope), file=out)
        else:
            print(f"{failure.code}: {failure.message}", file=err)
        return failure.exit_code
    except CliFailure as failure:
        print(f"{failure.code}: {failure.message}", file=err)
        return failure.exit_code


if __name__ == "__main__":
    raise SystemExit(main())
