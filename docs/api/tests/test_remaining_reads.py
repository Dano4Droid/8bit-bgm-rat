"""Behaviour tests for the remaining shaped reads (ticket 03).

``library``, ``generator``, ``songs``, ``playback`` and ``settings``
drive the real argument parser through the same injected transport as
``test_bgmrat_api`` (imported here for its harness): no TLS, no
sockets, no fixed ports. Assertions cover only stdout, stderr and the
exit code a caller sees.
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
                "chords": [],
                "bass": [{"id": 4, "name": "Bass A"}],
                "drums": [],
                "rhythms": [{"id": 1, "name": "Rhythm 1"}],
                "tones": [],
                "instruments": [{"id": 3, "name": "Square"}],
            }
        },
    }


def _generator_envelope():
    return {
        "ok": True,
        "result": {
            "generator": {
                "preset": None,
                "seed": 123456789,
                "bars": 8,
                "share_identical": True,
                "speed": 216,
                "meter": {"num": 4, "den": 4},
                "step": 16,
                "chord": 0,
                "bass": 4,
                "bass_quantize": 14,
                "bass_final_bar": 8,
                "drums": 4,
                "drums_final_bar": 4,
                "melo_tone": 11,
                "sub_tone": 11,
                "melo_lowest_note": 28,
                "melo_density": 2,
                "melo_use16": True,
                "transpose": 0,
                "layout": {"sub": True, "drums": True, "reverb": False},
            },
            "bpm": 133,
        },
    }


def _songs_envelope():
    return {
        "ok": True,
        "result": {
            "songs": [
                {
                    "name": "anthem",
                    "title": "Anthem",
                    "bpm": 140,
                    "bars": 16,
                    "patterns": 4,
                    "modified_unix_seconds": 1790000000,
                },
                {
                    "name": "draft",
                    "title": "Draft Song",
                    "bpm": None,
                    "bars": 0,
                    "patterns": 0,
                    "modified_unix_seconds": None,
                },
            ]
        },
    }


def _playback_envelope(looping=True):
    return {"ok": True, "result": {"kind": "song", "looping": looping}}


def _settings_envelope():
    return {"ok": True, "result": {"input_octave": 2}}


class GeneratorReadTests(unittest.TestCase):
    def test_generator_shows_every_field_in_api_order(self):
        transport = FakeTransport({"get_song_generator": _generator_envelope()})
        code, out, err = run_cli(["generator"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "preset = -\n"
            "seed = 123456789\n"
            "bars = 8\n"
            "share_identical = true\n"
            "speed = 216 (133 BPM)\n"
            "meter = 4/4\n"
            "step = 16\n"
            "chord = 0\n"
            "bass = 4\n"
            "bass_quantize = 14\n"
            "bass_final_bar = 8\n"
            "drums = 4\n"
            "drums_final_bar = 4\n"
            "melo_tone = 11\n"
            "sub_tone = 11\n"
            "melo_lowest_note = 28\n"
            "melo_density = 2\n"
            "melo_use16 = true\n"
            "transpose = 0\n"
            "layout = sub:true drums:true reverb:false\n",
        )
        self.assertNotIn("{", out)
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song_generator", {})],
        )


def _duration_envelope():
    return {
        "ok": True,
        "result": {
            "bpm": 120,
            "speed": 240,
            "meter": {"num": 4, "den": 4},
            "step": 16,
            "seconds_per_bar": 2.0,
            "play_start": 0,
            "play_end": 9,
            "play_range_bars": 10,
            "estimated_seconds": 20.0,
            "looping": True,
            "has_timing_overrides": False,
        },
    }


class DurationReadTests(unittest.TestCase):
    def test_duration_anchor_passes_through_op_unchanged(self):
        envelope = _duration_envelope()
        transport = FakeTransport({"get_song_duration": envelope})
        code, out, err = run_cli(["op", "get_song_duration"], transport)
        self.assertEqual((code, err), (0, ""))
        result = json.loads(out)
        self.assertEqual(result, envelope["result"])
        self.assertEqual(result["bpm"], 120)
        self.assertEqual(result["seconds_per_bar"], 2.0)
        self.assertEqual(result["estimated_seconds"], 20.0)
        self.assertEqual(result["play_range_bars"], 10)
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song_duration", {})],
        )


class SongsReadTests(unittest.TestCase):
    def test_songs_shows_the_table_with_nulls_as_dashes(self):
        transport = FakeTransport({"list_songs": _songs_envelope()})
        code, out, err = run_cli(["songs"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "name   title      bpm bars patterns modified\n"
            "anthem Anthem     140 16   4        1790000000\n"
            "draft  Draft Song -   0    0        -\n",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("list_songs", {})],
        )

    def test_songs_with_no_songs_shows_the_header_alone(self):
        transport = FakeTransport(
            {"list_songs": {"ok": True, "result": {"songs": []}}}
        )
        code, out, err = run_cli(["songs"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "name title bpm bars patterns modified\n")


class PlaybackAndSettingsReadTests(unittest.TestCase):
    def test_playback_shows_kind_and_looping(self):
        transport = FakeTransport({"get_playback": _playback_envelope()})
        code, out, err = run_cli(["playback"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "kind = song\nlooping = true\n")
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_playback", {})],
        )

    def test_playback_without_a_song_shows_looping_dash(self):
        transport = FakeTransport(
            {"get_playback": _playback_envelope(looping=None)}
        )
        code, out, err = run_cli(["playback"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "kind = song\nlooping = -\n")

    def test_playback_looping_off_shows_false(self):
        transport = FakeTransport(
            {"get_playback": _playback_envelope(looping=False)}
        )
        code, out, err = run_cli(["playback"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "kind = song\nlooping = false\n")

    def test_settings_shows_the_input_octave(self):
        transport = FakeTransport({"get_settings": _settings_envelope()})
        code, out, err = run_cli(["settings"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "input_octave = 2\n")
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_settings", {})],
        )


class RemainingReadsContractTests(unittest.TestCase):
    COMMANDS = (
        ("library", "get_library", _library_envelope),
        ("generator", "get_song_generator", _generator_envelope),
        ("songs", "list_songs", _songs_envelope),
        ("playback", "get_playback", _playback_envelope),
        ("settings", "get_settings", _settings_envelope),
    )

    def test_each_command_json_prints_the_full_envelope(self):
        for command, operation, builder in self.COMMANDS:
            with self.subTest(command=command):
                envelope = builder()
                transport = FakeTransport({operation: envelope})
                code, out, err = run_cli(["--json", command], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(json.loads(out), envelope)
                self.assertEqual(out.count("\n"), 1)

    def test_each_command_api_failure_exits_1(self):
        failure = {
            "ok": False,
            "error": {"code": "validation_failed", "message": "nope"},
        }
        for command, operation, _builder in self.COMMANDS:
            with self.subTest(command=command):
                transport = FakeTransport({operation: failure})
                code, out, err = run_cli([command], transport)
                self.assertEqual((code, out, err), (1, "", "validation_failed: nope\n"))
                transport = FakeTransport({operation: failure})
                code, out, err = run_cli(["--json", command], transport)
                self.assertEqual((code, err), (1, ""))
                self.assertEqual(json.loads(out), failure)

    def test_confirmation_needed_exits_3_including_under_json(self):
        failure = {
            "ok": False,
            "error": {"code": "confirmation_needed", "message": "pass confirm"},
        }
        transport = FakeTransport({"get_library": failure})
        code, out, err = run_cli(["library"], transport)
        self.assertEqual((code, out, err), (3, "", "confirmation_needed: pass confirm\n"))
        transport = FakeTransport({"get_library": failure})
        code, out, err = run_cli(["--json", "library"], transport)
        self.assertEqual((code, err), (3, ""))
        self.assertEqual(json.loads(out), failure)

    def test_misshapen_results_are_unreachable(self):
        for command, operation, _builder in self.COMMANDS:
            with self.subTest(command=command):
                transport = FakeTransport(
                    {operation: {"ok": True, "result": {}}}
                )
                code, out, err = run_cli([command], transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("unreachable:"), err)

    def test_missing_env_exits_2_without_calling(self):
        for command, operation, builder in self.COMMANDS:
            with self.subTest(command=command):
                transport = FakeTransport({operation: builder()})
                code, out, err = run_cli([command], transport, env={})
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("missing_env:"), err)
                self.assertEqual(transport.calls, [])

    def test_help_names_the_remaining_commands(self):
        transport = FakeTransport()
        code, out, err = run_cli(["--help"], transport)
        self.assertEqual((code, err), (0, ""))
        for needle in ("library", "generator", "songs", "playback", "settings"):
            self.assertIn(needle, out)


if __name__ == "__main__":
    unittest.main()
