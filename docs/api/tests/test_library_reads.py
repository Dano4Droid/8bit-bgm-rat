"""Behaviour tests for ``library [family] [id]`` reads (C2-interim).

Bare ``library`` and the family/id filters drive the real argument
parser through the same injected transport as ``test_bgmrat_api``
(imported here for its harness): no TLS, no sockets, no fixed ports.
``library chords <id>`` additionally decodes entry detail: the root
pitch-class only (from ``base`` or the last ``2`` cell of the mask),
never chord quality.
"""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from test_bgmrat_api import FakeTransport, run_cli  # noqa: E402


def _library_envelope():
    return {
        "ok": True,
        "result": {
            "library": {
                "presets": [
                    {"id": 0, "name": "Preset 1"},
                    {"id": 2, "name": "Preset 2"},
                ],
                "chords": [
                    {
                        "id": 24,
                        "name": "Custom: Am-C-Dm-F-Am-G-Dm-E",
                        "bars": 8,
                        "entries": [
                            {"loc": 0, "notes": "109039090209"},
                            {"loc": 16, "repeat": 0},
                            {"loc": 32, "notes": "902091090309"},
                        ],
                    },
                    {
                        "id": 25,
                        "name": "Override",
                        "bars": 4,
                        "entries": [
                            {"loc": 0, "notes": "902091090309", "base": 7},
                            {"loc": 16, "repeat": 0},
                        ],
                    },
                ],
                "bass": [{"id": 4, "name": "Bass A"}],
                "drums": [],
                "rhythms": [{"id": 1, "name": "Rhythm 1"}],
                "tones": [],
                "instruments": [{"id": 3, "name": "Square"}],
            }
        },
    }


def _library_envelope_with_edge_case_chords():
    envelope = _library_envelope()
    envelope["result"]["library"]["chords"] = [
        {
            "id": 26,
            "name": "Multi-root",
            "bars": 4,
            # Two `2` cells (at D, then A): the later one is the root.
            "entries": [{"loc": 0, "notes": "902091090209"}],
        },
        {
            "id": 27,
            "name": "Repeats",
            "bars": 8,
            "entries": [
                {"loc": 0, "notes": "109039090209"},
                {"loc": 16, "repeat": 0},
                {"loc": 32, "repeat": 1},
                {"loc": 48, "repeat": 99},
            ],
        },
        {
            "id": 28,
            "name": "NoRoot",
            "bars": 4,
            "entries": [{"loc": 0, "notes": "900091090309"}],
        },
        {
            "id": 29,
            "name": "",
            "bars": 4,
            "entries": [{"loc": 0, "notes": "109039090209"}],
        },
    ]
    return envelope


class LibraryReadTests(unittest.TestCase):
    def test_library_shows_all_seven_families_with_counts_and_rows(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "presets (2)\n"
            "  0 Preset 1\n"
            "  2 Preset 2\n"
            "chords (2)\n"
            "  24 Custom: Am-C-Dm-F-Am-G-Dm-E\n"
            "  25 Override\n"
            "bass (1)\n"
            "  4 Bass A\n"
            "drums (0)\n"
            "rhythms (1)\n"
            "  1 Rhythm 1\n"
            "tones (0)\n"
            "instruments (1)\n"
            "  3 Square\n",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_library", {})],
        )

    def test_library_family_shows_only_that_family(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "presets"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "presets (2)\n  0 Preset 1\n  2 Preset 2\n")
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "chords"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "chords (2)\n"
            "  24 Custom: Am-C-Dm-F-Am-G-Dm-E\n"
            "  25 Override\n",
        )
        self.assertNotIn("loc ", out)

    def test_library_family_and_id_shows_header_and_one_row(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "presets", "2"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "presets (2)\n  2 Preset 2\n")
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_library", {})],
        )

    def test_library_chord_detail_shows_loc_mask_and_repeat(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "chords", "24"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "24 Custom: Am-C-Dm-F-Am-G-Dm-E  bars=8\n"
            "  loc 0 A 109039090209\n"
            "  loc 16 repeat -> entry 0 (A)\n"
            "  loc 32 D 902091090309\n",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_library", {})],
        )

    def test_library_chord_detail_base_overrides_the_mask_root(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "chords", "25"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "25 Override  bars=4\n"
            "  loc 0 G 902091090309\n"
            "  loc 16 repeat -> entry 0 (G)\n",
        )

    def test_library_chord_detail_multi_root_mask_uses_the_last_2_cell(self):
        transport = FakeTransport(
            {"get_library": _library_envelope_with_edge_case_chords()}
        )
        code, out, err = run_cli(["library", "chords", "26"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "26 Multi-root  bars=4\n"
            "  loc 0 A 902091090209\n",
        )

    def test_library_chord_detail_repeat_parenthetical_omitted(self):
        transport = FakeTransport(
            {"get_library": _library_envelope_with_edge_case_chords()}
        )
        code, out, err = run_cli(["library", "chords", "27"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "27 Repeats  bars=8\n"
            "  loc 0 A 109039090209\n"
            "  loc 16 repeat -> entry 0 (A)\n"
            "  loc 32 repeat -> entry 1\n"
            "  loc 48 repeat -> entry 99\n",
        )

    def test_library_chord_detail_mask_without_2_or_base_falls_back_to_c(self):
        transport = FakeTransport(
            {"get_library": _library_envelope_with_edge_case_chords()}
        )
        code, out, err = run_cli(["library", "chords", "28"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "28 NoRoot  bars=4\n"
            "  loc 0 C 900091090309\n",
        )

    def test_library_chord_detail_empty_progression_name_renders_sanely(self):
        transport = FakeTransport(
            {"get_library": _library_envelope_with_edge_case_chords()}
        )
        code, out, err = run_cli(["library", "chords", "29"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "29   bars=4\n"
            "  loc 0 A 109039090209\n",
        )

    def test_library_unknown_id_exits_1_including_under_json(self):
        cases = (
            (["library", "chords", "99"], "not_found: no chords 99\n"),
            (["--json", "library", "chords", "99"], "not_found: no chords 99\n"),
            (["library", "presets", "99"], "not_found: no presets 99\n"),
        )
        for argv, expected_err in cases:
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_library": _library_envelope()})
                code, out, err = run_cli(argv, transport)
                self.assertEqual((code, out, err), (1, "", expected_err))
                self.assertEqual(
                    [(op, payload) for _ep, op, payload in transport.calls],
                    [("get_library", {})],
                )

    def test_library_json_success_through_family_and_id_filters(self):
        for argv in (
            ["--json", "library", "chords", "24"],
            ["--json", "library", "presets", "2"],
        ):
            with self.subTest(argv=argv):
                envelope = _library_envelope()
                transport = FakeTransport({"get_library": envelope})
                code, out, err = run_cli(argv, transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(json.loads(out), envelope)
                self.assertEqual(out.count("\n"), 1)
                self.assertEqual(
                    [(op, payload) for _ep, op, payload in transport.calls],
                    [("get_library", {})],
                )

    def test_library_unknown_family_is_usage_without_a_call(self):
        transport = FakeTransport({"get_library": _library_envelope()})
        code, out, err = run_cli(["library", "nope"], transport)
        self.assertEqual(code, 2)
        self.assertEqual(out, "")
        self.assertTrue(err.startswith("usage:"), err)
        self.assertEqual(transport.calls, [])


if __name__ == "__main__":
    unittest.main()
