"""Behaviour tests for the BGMrat API CLI (tickets 01-02: delivery, op, reads).

Cases drive the real argument parser in ``bgmrat_api.main`` through an
injected transport; the HTTPS transport retry cases instead stub the SSL
context factory and URL opener. No live server, sockets, or fixed ports.
Assertions cover only what a caller observes - stdout, stderr and the exit
code - plus the request and endpoint/payload handed to the transport or
opener.
"""

import ast
import contextlib
import copy
import http.client
import io
import json
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import bgmrat_api  # noqa: E402

MODULE_PATH = Path(bgmrat_api.__file__).resolve()

FULL_ENV = {
    "BGMRAT_API_URL": "https://127.0.0.1:51234",
    "BGMRAT_API_TOKEN": "token-from-env",
    "BGMRAT_API_CACERT": "C:/tmp/launch-cert.pem",
}

OK_SONG = {"ok": True, "result": {"filename": "x.bgmrat", "dirty": False}}


class FakeTransport:
    """Canned envelopes keyed by operation name; records every call."""

    def __init__(self, envelopes=None, error=None):
        self.envelopes = envelopes or {}
        self.error = error
        self.calls = []

    def __call__(self, endpoint, operation, payload):
        self.calls.append((endpoint, operation, copy.deepcopy(payload)))
        if self.error is not None:
            raise self.error
        return copy.deepcopy(self.envelopes[operation])


def run_cli(argv, transport, env=None, stdin_text="", stdin=None):
    out, err = io.StringIO(), io.StringIO()
    stream = stdin if stdin is not None else io.StringIO(stdin_text)
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = bgmrat_api.main(
            argv,
            transport=transport,
            env=dict(FULL_ENV if env is None else env),
            stdin=stream,
        )
    return code, out.getvalue(), err.getvalue()


class OpPassthroughTests(unittest.TestCase):
    def test_op_without_payload_sends_empty_object_and_prints_result(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(["op", "get_song"], transport)
        self.assertEqual(code, 0)
        self.assertEqual(err, "")
        self.assertEqual(out, '{"filename":"x.bgmrat","dirty":false}\n')
        self.assertEqual(len(transport.calls), 1)
        endpoint, operation, payload = transport.calls[0]
        self.assertEqual(operation, "get_song")
        self.assertEqual(payload, {})
        self.assertEqual(endpoint.url, FULL_ENV["BGMRAT_API_URL"])
        self.assertEqual(endpoint.token, FULL_ENV["BGMRAT_API_TOKEN"])
        self.assertEqual(endpoint.cacert, FULL_ENV["BGMRAT_API_CACERT"])

    def test_op_positional_json_payload_for_a_mutation(self):
        transport = FakeTransport(
            {"rename_pattern": {"ok": True, "result": {"pattern_id": 1, "name": "Lead"}}}
        )
        code, out, err = run_cli(
            ["op", "rename_pattern", '{"pattern_id": 1, "name": "Lead"}'], transport
        )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, '{"pattern_id":1,"name":"Lead"}\n')
        self.assertEqual(transport.calls[0][2], {"pattern_id": 1, "name": "Lead"})

    def test_op_dash_reads_the_payload_from_stdin(self):
        transport = FakeTransport(
            {"rename_pattern": {"ok": True, "result": {"pattern_id": 2, "name": "Bass"}}}
        )
        code, out, err = run_cli(
            ["op", "rename_pattern", "-"],
            transport,
            stdin_text='{"pattern_id": 2, "name": "Bass"}\n',
        )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(transport.calls[0][2], {"pattern_id": 2, "name": "Bass"})
        self.assertEqual(out, '{"pattern_id":2,"name":"Bass"}\n')

    def test_op_non_object_json_is_bad_payload_and_never_calls(self):
        for payload in ('[1, 2]', '"text"', "42", "null", "true"):
            with self.subTest(payload=payload):
                transport = FakeTransport({"get_song": OK_SONG})
                code, out, err = run_cli(["op", "get_song", payload], transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("bad_payload:"), err)
                self.assertEqual(transport.calls, [])

    def test_op_unparseable_json_is_bad_payload(self):
        for argv_payload, stdin_text in (("{not json", ""), ("-", "{not json"), ("-", ""), ("-", "[1]")):
            with self.subTest(payload=argv_payload, stdin=stdin_text):
                transport = FakeTransport({"get_song": OK_SONG})
                code, out, err = run_cli(
                    ["op", "get_song", argv_payload], transport, stdin_text=stdin_text
                )
                self.assertEqual(code, 2)
                self.assertTrue(err.startswith("bad_payload:"), err)
                self.assertEqual(transport.calls, [])

    def test_op_unreadable_stdin_is_bad_payload(self):
        class BrokenStdin:
            def read(self):
                raise OSError("stdin vanished")

        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(["op", "get_song", "-"], transport, stdin=BrokenStdin())
        self.assertEqual(code, 2)
        self.assertTrue(err.startswith("bad_payload:"), err)
        self.assertEqual(transport.calls, [])

    def test_op_file_reads_payload_from_file(self):
        transport = FakeTransport(
            {"rename_pattern": {"ok": True, "result": {"pattern_id": 3, "name": "Lead"}}}
        )
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "payload.json"
            path.write_text('{"pattern_id": 3, "name": "Lead"}\n', encoding="utf-8")
            code, out, err = run_cli(
                ["op", "rename_pattern", "--file", str(path)], transport
            )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, '{"pattern_id":3,"name":"Lead"}\n')
        self.assertEqual(transport.calls[0][2], {"pattern_id": 3, "name": "Lead"})

    def test_op_missing_or_unreadable_file_is_bad_payload_and_never_calls(self):
        for label in ("missing", "directory"):
            with self.subTest(label=label):
                transport = FakeTransport({"get_song": OK_SONG})
                with tempfile.TemporaryDirectory() as tmp:
                    path = Path(tmp) / "payload.json"
                    if label == "directory":
                        path.mkdir()
                    code, out, err = run_cli(
                        ["op", "get_song", "--file", str(path)], transport
                    )
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("bad_payload:"), err)
                self.assertEqual(transport.calls, [])

    def test_op_invalid_or_non_object_file_is_bad_payload_and_never_calls(self):
        for contents in ("{not json", "[1, 2]", '"text"', ""):
            with self.subTest(contents=contents):
                transport = FakeTransport({"get_song": OK_SONG})
                with tempfile.TemporaryDirectory() as tmp:
                    path = Path(tmp) / "payload.json"
                    path.write_text(contents, encoding="utf-8")
                    code, out, err = run_cli(
                        ["op", "get_song", "--file", str(path)], transport
                    )
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("bad_payload:"), err)
                self.assertEqual(transport.calls, [])

    def test_op_file_with_positional_payload_is_usage_and_never_calls(self):
        variants = (
            ("inline", '{"pattern_id": 1}'),
            ("dash", "-"),
        )
        for label, payload in variants:
            with self.subTest(label=label):
                transport = FakeTransport(
                    {"rename_pattern": {"ok": True, "result": {"pattern_id": 3}}}
                )
                with tempfile.TemporaryDirectory() as tmp:
                    path = Path(tmp) / "payload.json"
                    path.write_text('{"pattern_id": 3}\n', encoding="utf-8")
                    argv = (
                        ["op", "rename_pattern", payload, "--file", str(path)]
                        if label == "inline"
                        else ["op", "rename_pattern", "--file", str(path), payload]
                    )
                    code, out, err = run_cli(
                        argv, transport, stdin_text='{"pattern_id": 9}\n'
                    )
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("usage:"), err)
                self.assertEqual(transport.calls, [])

    def test_op_result_that_is_not_an_object_prints_as_compact_json(self):
        for result, expected in (([1, 2], "[1,2]\n"), ("text", '"text"\n'), (None, "null\n")):
            with self.subTest(result=result):
                transport = FakeTransport({"opaque": {"ok": True, "result": result}})
                code, out, err = run_cli(["op", "opaque"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(out, expected)


class EndpointResolutionTests(unittest.TestCase):
    def test_missing_env_after_flags_exits_2(self):
        for env in ({}, {"BGMRAT_API_URL": "https://127.0.0.1:1"}):
            with self.subTest(env=env):
                transport = FakeTransport({"get_song": OK_SONG})
                code, out, err = run_cli(["op", "get_song"], transport, env=env)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("missing_env:"), err)
                self.assertEqual(transport.calls, [])

    def test_missing_env_message_names_the_absent_variables(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, _out, err = run_cli(["op", "get_song"], transport, env={})
        self.assertEqual(code, 2)
        for name in ("BGMRAT_API_URL", "BGMRAT_API_TOKEN", "BGMRAT_API_CACERT"):
            self.assertIn(name, err)

    def test_flags_supply_the_endpoint_when_env_is_absent(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(
            [
                "--url", "https://127.0.0.1:7777",
                "--token", "flag-token",
                "--cacert", "C:/tmp/flag.pem",
                "op", "get_song",
            ],
            transport,
            env={},
        )
        self.assertEqual((code, err), (0, ""))
        endpoint = transport.calls[0][0]
        self.assertEqual(endpoint.url, "https://127.0.0.1:7777")
        self.assertEqual(endpoint.token, "flag-token")
        self.assertEqual(endpoint.cacert, "C:/tmp/flag.pem")

    def test_flags_beat_a_wrong_environment_value(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, _out, err = run_cli(
            ["--url", "https://127.0.0.1:7777", "op", "get_song"], transport
        )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(transport.calls[0][0].url, "https://127.0.0.1:7777")
        # Untouched values still resolve from the environment.
        self.assertEqual(transport.calls[0][0].token, FULL_ENV["BGMRAT_API_TOKEN"])

    def test_global_flags_after_the_subcommand_also_apply(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(
            ["op", "get_song", "--url", "https://127.0.0.1:8888", "--json"], transport
        )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(transport.calls[0][0].url, "https://127.0.0.1:8888")
        self.assertEqual(out, '{"ok":true,"result":{"filename":"x.bgmrat","dirty":false}}\n')


class FailureContractTests(unittest.TestCase):
    def test_unreachable_from_the_transport_exits_2(self):
        for error in (
            bgmrat_api.CliFailure("unreachable", "connection refused"),
            urllib.error.URLError("connection refused"),
            TimeoutError("timed out"),
            ValueError("unknown url type: '::::'"),
            http.client.BadStatusLine("garbled reply"),
        ):
            with self.subTest(error=repr(error)):
                transport = FakeTransport(error=error)
                code, out, err = run_cli(["op", "get_song"], transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("unreachable:"), err)

    def test_non_envelope_responses_are_unreachable(self):
        for envelope in (["not", "an", "envelope"], {"nope": 1}, {"ok": True}, {"ok": False, "error": {"code": "x"}}):
            with self.subTest(envelope=envelope):
                transport = FakeTransport({"get_song": envelope})
                code, out, err = run_cli(["op", "get_song"], transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("unreachable:"), err)

    def test_api_failure_exits_1_with_code_message_on_stderr(self):
        transport = FakeTransport(
            {
                "rename_pattern": {
                    "ok": False,
                    "error": {"code": "validation_failed", "message": "bad name"},
                }
            }
        )
        code, out, err = run_cli(["op", "rename_pattern", "{}"], transport)
        self.assertEqual(code, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "validation_failed: bad name\n")

    def test_api_failure_codes_colliding_with_cli_codes_still_exit_1(self):
        # The exit-2 spellings are CLI-level only; an API verdict
        # carrying one of those code strings is still an API failure.
        transport = FakeTransport(
            {
                "get_song": {
                    "ok": False,
                    "error": {"code": "unreachable", "message": "app says no"},
                }
            }
        )
        code, out, err = run_cli(["op", "get_song"], transport)
        self.assertEqual(code, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "unreachable: app says no\n")

    def test_confirmation_needed_exits_3(self):
        transport = FakeTransport(
            {
                "delete_song": {
                    "ok": False,
                    "error": {"code": "confirmation_needed", "message": "pass confirm"},
                }
            }
        )
        code, out, err = run_cli(["op", "delete_song", "{}"], transport)
        self.assertEqual(code, 3)
        self.assertEqual(out, "")
        self.assertEqual(err, "confirmation_needed: pass confirm\n")

    def test_usage_errors_exit_2(self):
        cases = (
            [],
            ["frobnicate"],
            ["op"],
            ["op", "get_song", "{}", "extra"],
            ["--nope", "op", "get_song"],
        )
        for argv in cases:
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": OK_SONG})
                code, out, err = run_cli(argv, transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("usage:"), err)
                self.assertEqual(transport.calls, [])

    def test_json_success_prints_the_full_envelope(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(["--json", "op", "get_song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, '{"ok":true,"result":{"filename":"x.bgmrat","dirty":false}}\n')
        self.assertEqual(json.loads(out), OK_SONG)

    def test_json_api_failure_prints_envelope_on_stdout_and_nothing_on_stderr(self):
        envelope = {
            "ok": False,
            "error": {"code": "confirmation_needed", "message": "pass confirm"},
        }
        transport = FakeTransport({"delete_song": envelope})
        code, out, err = run_cli(["--json", "op", "delete_song"], transport)
        self.assertEqual(code, 3)
        self.assertEqual(err, "")
        self.assertEqual(
            out, '{"ok":false,"error":{"code":"confirmation_needed","message":"pass confirm"}}\n'
        )

    def test_json_does_not_change_cli_level_failures(self):
        transport = FakeTransport({"get_song": OK_SONG})
        code, out, err = run_cli(["--json", "op", "get_song"], transport, env={})
        self.assertEqual(code, 2)
        self.assertEqual(out, "")
        self.assertTrue(err.startswith("missing_env:"), err)


class _FailingBody(io.BytesIO):
    def __init__(self, error_factory):
        super().__init__()
        self._error_factory = error_factory

    def read(self, *args):
        raise self._error_factory()


def _http_404(request, body):
    return urllib.error.HTTPError(request.full_url, 404, "Not Found", {}, body)


class HttpsTransportRetryTests(unittest.TestCase):
    def _run_with_stubs(self, opener):
        context = object()
        with mock.patch.object(
            bgmrat_api.ssl, "create_default_context", return_value=context
        ) as factory, mock.patch.object(
            bgmrat_api.urllib.request, "urlopen", side_effect=opener
        ) as opened:
            code, out, err = run_cli(["op", "frobnicate"], None)
        factory.assert_called_once_with(cafile=FULL_ENV["BGMRAT_API_CACERT"])
        for call in opened.call_args_list:
            self.assertIs(call.kwargs["context"], context)
            self.assertEqual(call.kwargs["timeout"], bgmrat_api.REQUEST_TIMEOUT_SECONDS)
        return code, out, err, opened

    def test_reset_error_body_retries_once_with_close_and_reports_unknown_operation(self):
        attempts = []
        envelope = {
            "ok": False,
            "error": {"code": "unknown_operation", "message": "no such op"},
        }

        def opener(request, *, context=None, timeout=None):
            attempts.append(request)
            if len(attempts) == 1:
                raise _http_404(
                    request,
                    _FailingBody(
                        lambda: ConnectionResetError(10054, "Connection reset by peer")
                    ),
                )
            raise _http_404(request, io.BytesIO(json.dumps(envelope).encode("utf-8")))

        code, out, err, opened = self._run_with_stubs(opener)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err, "unknown_operation: no such op\n")
        self.assertEqual(opened.call_count, 2)
        first, retry = attempts
        self.assertIsNone(first.get_header("Connection"))
        self.assertEqual(retry.get_header("Connection"), "close")
        retry_headers = dict(retry.headers)
        self.assertEqual(retry_headers.pop("Connection"), "close")
        self.assertEqual(retry_headers, dict(first.headers))
        self.assertEqual(
            (retry.full_url, retry.data, retry.method),
            (first.full_url, first.data, first.method),
        )

    def test_retry_that_resets_or_returns_non_envelope_is_unreachable(self):
        cases = (
            (
                "retry resets",
                lambda: ConnectionResetError(10054, "Connection reset by peer"),
                lambda request: _http_404(
                    request,
                    _FailingBody(
                        lambda: ConnectionResetError(10054, "Connection reset by peer")
                    ),
                ),
            ),
            (
                "retry body is not an envelope",
                lambda: http.client.IncompleteRead(b"partial"),
                lambda request: _http_404(
                    request, io.BytesIO(b'{"not":"an envelope"}')
                ),
            ),
        )
        for label, first_error, retry_reply in cases:
            with self.subTest(case=label):
                attempts = []

                def opener(request, *, context=None, timeout=None):
                    attempts.append(request)
                    if len(attempts) == 1:
                        raise _http_404(request, _FailingBody(first_error))
                    raise retry_reply(request)

                code, out, err, opened = self._run_with_stubs(opener)
                self.assertEqual((code, out), (2, ""))
                self.assertTrue(err.startswith("unreachable:"), err)
                self.assertEqual(opened.call_count, 2)
                self.assertEqual(len(attempts), 2)
                self.assertEqual(attempts[1].get_header("Connection"), "close")


class HelpAndCallHelperTests(unittest.TestCase):
    def test_help_exits_0_and_names_the_global_options_and_op(self):
        transport = FakeTransport()
        code, out, err = run_cli(["--help"], transport)
        self.assertEqual(code, 0)
        self.assertEqual(err, "")
        for needle in ("--url", "--token", "--cacert", "--json", "op"):
            self.assertIn(needle, out)

    def test_help_states_the_display_spelling_mapping(self):
        transport = FakeTransport()
        code, out, err = run_cli(["--help"], transport)
        self.assertEqual((code, err), (0, ""))
        collapsed = " ".join(out.split())
        mapping = (
            "'.' hold -> null",
            "'-' rest -> -1",
            "'<int>' pitch -> same integer",
            "':<lowerhex>' drum key -> same string",
        )
        for needle in mapping + ("song", "patterns", "pattern"):
            self.assertIn(needle, collapsed)
        readme = (MODULE_PATH.parent / "README.md").read_text(encoding="utf-8")
        collapsed_readme = " ".join(readme.split())
        for needle in mapping:
            self.assertIn(needle, collapsed_readme)

    def test_call_helper_returns_the_envelope(self):
        transport = FakeTransport({"get_song": OK_SONG})
        endpoint = bgmrat_api.Endpoint(
            url=FULL_ENV["BGMRAT_API_URL"],
            token=FULL_ENV["BGMRAT_API_TOKEN"],
            cacert=FULL_ENV["BGMRAT_API_CACERT"],
        )
        envelope = bgmrat_api.call("get_song", {}, endpoint=endpoint, transport=transport)
        self.assertEqual(envelope, OK_SONG)
        self.assertEqual(transport.calls[0][1:], ("get_song", {}))

    def test_unicode_result_prints_literally_not_escaped(self):
        transport = FakeTransport(
            {"get_song": {"ok": True, "result": {"title": "café ♪"}}}
        )
        code, out, err = run_cli(["op", "get_song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, '{"title":"café ♪"}\n')

    def test_read_ops_matches_the_call_literals_in_the_source(self):
        source = MODULE_PATH.read_text(encoding="utf-8")
        tree = ast.parse(source)
        literals = set()
        for node in ast.walk(tree):
            if (
                isinstance(node, ast.Call)
                and isinstance(node.func, ast.Name)
                and node.func.id in ("call", "_run_operation")
                and node.args
                and isinstance(node.args[0], ast.Constant)
                and isinstance(node.args[0].value, str)
            ):
                literals.add(node.args[0].value)
            if (
                isinstance(node, ast.Assign)
                and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name)
                and node.targets[0].id == "_READ_OPERATION_BY_COMMAND"
                and isinstance(node.value, ast.Dict)
            ):
                literals.update(
                    value.value
                    for value in node.value.values
                    if isinstance(value, ast.Constant)
                    and isinstance(value.value, str)
                )
        self.assertEqual(literals, set(bgmrat_api.READ_OPS))
        # The Rust drift check reads this one single-line literal.
        lines = [line for line in source.splitlines() if line.startswith("READ_OPS = (")]
        self.assertEqual(len(lines), 1)
        self.assertTrue(lines[0].rstrip().endswith(")"), lines[0])


if __name__ == "__main__":
    unittest.main()
