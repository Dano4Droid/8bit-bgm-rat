"""BGMrat operation API CLI: the chat agent's front-end to the localhost API.

Canonical source lives in ``docs/api/``, is compiled into the app binary,
and is materialized per chat run with ``BGMRAT_API_CLI`` pointing at the
copy. Invoke as ``python "$BGMRAT_API_CLI" ...`` (no shebang/PATH assumption).

Transport seam: ``transport(endpoint, operation, payload) -> envelope``
(production: ``_https_transport``, HTTPS POST trusting the launch cert,
hostname checked, 15s timeout). HTTP error statuses still carry an
envelope to judge; connect/TLS/timeout and non-JSON/non-envelope bodies
are ``unreachable``. Success prints compact JSON; API failures print
``code: message`` on stderr (exit 1, or 3 for ``confirmation_needed``);
CLI-level failures (``usage``/``bad_payload``/``missing_env``/
``unreachable``) exit 2 and ignore ``--json``. ``--json`` prints the full
envelope on success and on API failure (stdout, nothing on stderr).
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
# passthrough uses a variable, so this stays empty until the shaped
# reads land (tickets 02/03); Python AST + Rust drift tests pin it.
READ_OPS = ()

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


def _https_transport(endpoint, operation, payload):
    url = endpoint.url.rstrip("/") + "/op/" + urllib.parse.quote(operation, safe="")
    body = json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    request = urllib.request.Request(
        url,
        data=body,
        method="POST",
        headers={
            "Authorization": f"Bearer {endpoint.token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
    )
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
        raw = error.read()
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
        help="print the full compact envelope on success and on API failure",
    )


def build_parser():
    parser = _Parser(
        prog="bgmrat_api",
        description="BGMrat operation API CLI (see docs/api/README.md).",
    )
    _add_global_options(parser, suppress_defaults=False)
    subcommands = parser.add_subparsers(dest="command", required=True, parser_class=_Parser)
    op = subcommands.add_parser(
        "op", help="call any operation: op <name> [payload|-]"
    )
    _add_global_options(op, suppress_defaults=True)
    op.add_argument("name", help="operation name, e.g. get_song")
    op.add_argument(
        "payload",
        nargs="?",
        help='JSON object payload; "-" reads stdin; omitted means {}',
    )
    return parser


def _parse_payload(raw, stdin):
    if raw is None:
        return {}
    if raw == "-":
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
            payload = _parse_payload(args.payload, in_stream)
            endpoint = resolve_endpoint(
                url=args.url, token=args.token, cacert=args.cacert, env=env
            )
            envelope = call(args.name, payload, endpoint=endpoint, transport=transport)
            print(_compact(envelope if json_mode else envelope["result"]), file=out)
            return 0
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
