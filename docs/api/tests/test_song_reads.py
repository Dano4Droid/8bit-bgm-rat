"""Behaviour tests for the BGMrat API CLI shaped reads (ticket 02).

``song``, ``patterns`` and ``pattern`` drive the real argument parser
through the same injected transport as the delivery/op suite in
``test_bgmrat_api`` (imported here for its harness, so the two files
stay inside the size ceiling): no TLS, no sockets, no fixed ports.
Assertions cover only stdout, stderr and the exit code a caller sees.
"""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from test_bgmrat_api import FakeTransport, run_cli  # noqa: E402


def _lane(note=None):
    return {"note": note}


def _step(
    melody=None,
    bass=None,
    sub=None,
    drums=None,
    reverb=None,
    speed=None,
    meter=None,
    step_denominator=None,
):
    return {
        "speed": speed,
        "meter": meter,
        "step": step_denominator,
        "melody": _lane(melody),
        "bass": _lane(bass),
        "sub": _lane(sub),
        "drums": _lane(drums),
        "reverb": _lane(reverb),
    }


def _pattern(pattern_id, name, span_locs, edits=None, layout=None, chord=None):
    steps = [_step() for _ in range(16)]
    for index, changes in (edits or {}).items():
        steps[index] = _step(**changes)
    pattern = {
        "id": pattern_id,
        "name": name,
        "chord_spans": [{"loc": loc, "notes": "200000000000"} for loc in span_locs],
        "steps": steps,
    }
    if layout is not None:
        pattern["layout"] = layout
    if chord is not None:
        pattern["chord"] = chord
    return pattern


def _lead_pattern():
    pattern = _pattern(
        1,
        "Lead",
        [0, 8],
        edits={
            0: {
                "melody": 36,
                "sub": -1,
                "drums": ":a",
                "reverb": 12,
                "speed": 200,
                "meter": {"num": 3, "den": 4},
            },
            1: {"bass": 40, "drums": -1},
            2: {"melody": -1, "sub": 24, "drums": ":1", "reverb": 7},
            4: {"step_denominator": 8},
        },
        chord="C",
    )
    pattern["steps"][0]["bass"]["gate"] = 8
    pattern["steps"][14]["melody"].update({"tone": 11, "volume": 6})
    return pattern


def _plain_pattern():
    return _pattern(
        22,
        "BassLine",
        [0],
        layout={"sub": True, "drums": True, "reverb": False},
    )


def _song_envelope(
    *,
    filename="anthem",
    dirty=True,
    patterns=None,
    arrangement=(1, 22),
    loop=True,
    play_start=0,
    play_end=1,
    title=None,
    chords=None,
):
    document = {
        "generator": {
            "seed": 42,
            "bars": 8,
            "chord": 3,
            "bass": 4,
            "drums": 5,
            "speed": 216,
        },
        "patterns": patterns if patterns is not None else [_lead_pattern(), _plain_pattern()],
        "arrangement": list(arrangement),
        "playback": {
            "loop": loop,
            "play_start": play_start,
            "play_end": play_end,
        },
    }
    if title is not None:
        document["metadata"] = {"title": title}
    if chords is not None:
        document["libraries"] = {"chords": chords}
    return {
        "ok": True,
        "result": {
            "filename": filename,
            "dirty": dirty,
            "document": document,
        },
    }


class SongReadTests(unittest.TestCase):
    def test_song_shows_binding_playback_table_arrangement_and_generator(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "file anthem (dirty)\n"
            "playback loop=on range=0..1\n"
            "id name     spans layout\n"
            "1  Lead     2     default\n"
            "22 BassLine 1     override\n"
            "arrangement: 1:Lead, 22:BassLine\n"
            "generator: seed=42 bars=8 chord=3 bass=4 drums=5 speed=216\n",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song", {})],
        )

    def test_song_save_less_shows_dash_filename_and_clean_flag(self):
        envelope = _song_envelope(
            filename=None, dirty=False, loop=False, play_start=2, play_end=5
        )
        transport = FakeTransport({"get_song": envelope})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(lines[0], "file - (clean)")
        self.assertEqual(lines[1], "playback loop=off range=2..5")

    def test_song_dirty_saved_and_clean_saved_flags(self):
        for dirty, word in ((True, "dirty"), (False, "clean")):
            with self.subTest(dirty=dirty):
                transport = FakeTransport(
                    {"get_song": _song_envelope(dirty=dirty)}
                )
                code, out, err = run_cli(["song"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertTrue(out.startswith(f"file anthem ({word})\n"), out)

    def test_song_empty_arrangement_shows_dash(self):
        transport = FakeTransport(
            {"get_song": _song_envelope(arrangement=())}
        )
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertIn("arrangement: -\n", out)

    def test_song_title_appended_to_file_line_when_present(self):
        transport = FakeTransport({"get_song": _song_envelope(title="Anthem Title")})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out.splitlines()[0], 'file anthem (dirty) — "Anthem Title"')

    def test_song_title_omitted_when_empty_missing_or_non_string(self):
        cases = (
            ("missing", {}),
            ("empty", {"title": ""}),
            ("whitespace", {"title": "   "}),
            ("non-string", {"title": 42}),
        )
        for label, kwargs in cases:
            with self.subTest(label=label):
                transport = FakeTransport({"get_song": _song_envelope(**kwargs)})
                code, out, err = run_cli(["song"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(out.splitlines()[0], "file anthem (dirty)")

    def test_song_arrangement_dangling_id_or_empty_name_shows_dash(self):
        transport = FakeTransport({"get_song": _song_envelope(arrangement=(1, 99))})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertIn("arrangement: 1:Lead, 99:-\n", out)
        transport = FakeTransport(
            {"get_song": _song_envelope(patterns=[_pattern(5, "", [0])], arrangement=(5,))}
        )
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertIn("arrangement: 5:-\n", out)

    def test_song_generator_chord_name_shown_when_found(self):
        envelope = _song_envelope(chords=[{"id": 9, "name": "Cm"}, {"id": 3, "name": "Am"}])
        transport = FakeTransport({"get_song": envelope})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertIn('generator: seed=42 bars=8 chord=3 "Am" bass=4 drums=5 speed=216\n', out)

    def test_song_generator_chord_bare_when_not_found(self):
        for chords in ([{"id": 9, "name": "Cm"}], []):
            with self.subTest(chords=chords):
                transport = FakeTransport({"get_song": _song_envelope(chords=chords)})
                code, out, err = run_cli(["song"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertIn("chord=3 bass=4", out)

    def test_song_generator_chord_bare_when_libraries_missing(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertIn("chord=3 bass=4", out)

    def test_patterns_prints_the_table_alone(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["patterns"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "id name     spans layout\n"
            "1  Lead     2     default\n"
            "22 BassLine 1     override\n",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song", {})],
        )

    def test_song_and_patterns_json_print_the_full_envelope(self):
        for argv in (["--json", "song"], ["--json", "patterns"]):
            with self.subTest(argv=argv):
                envelope = _song_envelope()
                transport = FakeTransport({"get_song": envelope})
                code, out, err = run_cli(argv, transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(json.loads(out), envelope)
                self.assertEqual(out.count("\n"), 1)

    def test_song_api_failure_exits_1_and_json_mode_uses_stdout(self):
        failure = {
            "ok": False,
            "error": {"code": "validation_failed", "message": "no song"},
        }
        transport = FakeTransport({"get_song": failure})
        code, out, err = run_cli(["song"], transport)
        self.assertEqual((code, out, err), (1, "", "validation_failed: no song\n"))
        transport = FakeTransport({"get_song": failure})
        code, out, err = run_cli(["--json", "song"], transport)
        self.assertEqual((code, err), (1, ""))
        self.assertEqual(json.loads(out), failure)

    def test_song_missing_env_exits_2_without_calling(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["song"], transport, env={})
        self.assertEqual(code, 2)
        self.assertEqual(out, "")
        self.assertTrue(err.startswith("missing_env:"), err)
        self.assertEqual(transport.calls, [])


class MisshapenResultTests(unittest.TestCase):
    def test_misshapen_get_song_results_are_unreachable(self):
        def wrap(result):
            return {"ok": True, "result": result}

        base = {"filename": "x", "dirty": False}
        bad_steps = [{"id": 1, "name": "Lead", "chord_spans": [], "steps": "nope"}]
        cases = (
            (["song"], wrap(base)),
            (["patterns"], wrap({**base, "document": {"patterns": {"id": 1}}})),
            (["pattern", "1"], wrap({**base, "document": {"patterns": bad_steps}})),
        )
        for argv, envelope in cases:
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": envelope})
                code, out, err = run_cli(argv, transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("unreachable:"), err)


class PatternReadTests(unittest.TestCase):
    def test_pattern_shows_header_ruler_lanes_and_visible_timing(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "1"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(len(lines), 10)
        self.assertEqual(
            lines[0],
            "pattern 1 Lead | 16 steps | chord spans: 2 (loc 0, 8)  chord: C",
        )
        self.assertEqual(lines[1].split(), [str(i) for i in range(16)])
        expected = {
            "melody": ["36", ".", "-"] + ["."] * 13,
            "bass": [".", "40", "."] + ["."] * 13,
            "sub": ["-", ".", "24"] + ["."] * 13,
            "drums": [":a", "-", ":1"] + ["."] * 13,
            "reverb": ["12", ".", "7"] + ["."] * 13,
        }
        for line, lane in zip(lines[2:7], ("melody", "bass", "sub", "drums", "reverb")):
            tokens = line.split()
            self.assertEqual(tokens[0], lane)
            self.assertEqual(tokens[1:], expected[lane], line)
        self.assertEqual(
            lines[7],
            "stats: melody 1 onset pitch 36; bass 1 onset pitch 40; "
            "sub 1 onset pitch 24; drums 2 onsets; "
            "reverb 2 onsets pitches 7-12",
        )
        self.assertEqual(
            lines[8], "timing: 0 speed=200; 0 meter=3/4; 4 step=8"
        )
        self.assertEqual(
            lines[9],
            "controls: melody step 14 tone=11 volume=6; bass step 0 gate=8",
        )
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song", {})],
        )

    def test_pattern_without_overrides_shows_timing_dash(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "22"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(
            lines[0],
            "pattern 22 BassLine | 16 steps | chord spans: 1 (loc 0)",
        )
        self.assertEqual(lines[-2], "timing: -")
        self.assertEqual(lines[-1], "controls: -")
        for line in lines[2:7]:
            self.assertEqual(line.split()[1:], ["."] * 16)

    def test_pattern_with_no_chord_spans_shows_loc_dash(self):
        for chord in (None, "missing"):
            with self.subTest(chord=chord):
                pattern = _pattern(7, "Empty", [])
                if chord == "missing":
                    pattern.pop("chord", None)
                else:
                    pattern["chord"] = None
                envelope = _song_envelope(patterns=[pattern])
                transport = FakeTransport({"get_song": envelope})
                code, out, err = run_cli(["pattern", "7"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(
                    out.splitlines()[0],
                    "pattern 7 Empty | 16 steps | chord spans: 0 (loc -)",
                )
                self.assertEqual(out.splitlines()[-1], "controls: -")

    def test_pattern_slice_both_bounds_is_inclusive_and_aligned(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(
            ["pattern", "1", "--from", "1", "--to", "2"], transport
        )
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out,
            "pattern 1 Lead | 16 steps | chord spans: 2 (loc 0, 8)  chord: C\n"
            "       1  2\n"
            "melody .  -\n"
            "bass   40 .\n"
            "sub    .  24\n"
            "drums  -  :1\n"
            "reverb .  7\n"
            "stats: melody 1 onset pitch 36; bass 1 onset pitch 40; "
            "sub 1 onset pitch 24; drums 2 onsets; "
            "reverb 2 onsets pitches 7-12\n"
            "timing: -\n"
            "controls: melody step 14 tone=11 volume=6; bass step 0 gate=8\n",
        )

    def test_pattern_from_only_runs_to_the_last_step(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(
            ["pattern", "1", "--from", "14"], transport
        )
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(lines[1].split(), ["14", "15"])
        self.assertEqual(lines[-2], "timing: -")
        self.assertEqual(
            lines[-1],
            "controls: melody step 14 tone=11 volume=6; bass step 0 gate=8",
        )

    def test_pattern_to_only_starts_at_step_zero(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "1", "--to", "0"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(lines[1].split(), ["0"])
        self.assertEqual(lines[2].split(), ["melody", "36"])
        self.assertEqual(lines[-2], "timing: 0 speed=200; 0 meter=3/4")
        self.assertEqual(
            lines[-1],
            "controls: melody step 14 tone=11 volume=6; bass step 0 gate=8",
        )

    def test_pattern_stats_counts_onsets_and_pitches_on_lead(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "1"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(
            lines[-3],
            "stats: melody 1 onset pitch 36; bass 1 onset pitch 40; "
            "sub 1 onset pitch 24; drums 2 onsets; "
            "reverb 2 onsets pitches 7-12",
        )
        self.assertTrue(lines[-2].startswith("timing: "))

    def test_pattern_stats_empty_lanes_on_plain_pattern(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "22"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(
            lines[-3],
            "stats: melody empty; bass empty; sub empty; drums empty; reverb empty",
        )
        self.assertEqual(lines[-2], "timing: -")
        self.assertEqual(lines[-1], "controls: -")

    def test_pattern_stats_identical_under_slice(self):
        expected = (
            "stats: melody 1 onset pitch 36; bass 1 onset pitch 40; "
            "sub 1 onset pitch 24; drums 2 onsets; "
            "reverb 2 onsets pitches 7-12"
        )
        for argv in (
            ["pattern", "1"],
            ["pattern", "1", "--from", "1", "--to", "2"],
            ["pattern", "1", "--from", "14"],
            ["pattern", "1", "--to", "0"],
        ):
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": _song_envelope()})
                code, out, err = run_cli(argv, transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(out.splitlines()[-3], expected)

    def test_pattern_stats_single_pitch_vs_pitch_range(self):
        pattern = _pattern(
            9,
            "Stats",
            [0],
            edits={
                0: {"melody": 30, "bass": 36, "drums": ":a"},
                1: {"melody": 35},
            },
        )
        transport = FakeTransport({"get_song": _song_envelope(patterns=[pattern])})
        code, out, err = run_cli(["pattern", "9"], transport)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(
            out.splitlines()[-3],
            "stats: melody 2 onsets pitches 30-35; bass 1 onset pitch 36; "
            "sub empty; drums 1 onset; reverb empty",
        )

    def test_pattern_json_prints_the_raw_pattern_unsliced(self):
        for argv in (
            ["--json", "pattern", "1"],
            ["pattern", "1", "--from", "1", "--to", "2", "--json"],
        ):
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": _song_envelope()})
                code, out, err = run_cli(argv, transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(json.loads(out), _lead_pattern())
                self.assertEqual(out.count("\n"), 1)

    def test_pattern_header_chord_only_for_non_null_string(self):
        cases = (
            ("null", None, "pattern 7 Empty | 16 steps | chord spans: 1 (loc 0)"),
            ("missing", "missing", "pattern 7 Empty | 16 steps | chord spans: 1 (loc 0)"),
            ("symbol", "Dm7", "pattern 7 Empty | 16 steps | chord spans: 1 (loc 0)  chord: Dm7"),
        )
        for label, chord, expected_header in cases:
            with self.subTest(label=label):
                pattern = _pattern(7, "Empty", [0])
                if chord == "missing":
                    pattern.pop("chord", None)
                elif chord is not None:
                    pattern["chord"] = chord
                transport = FakeTransport({"get_song": _song_envelope(patterns=[pattern])})
                code, out, err = run_cli(["pattern", "7"], transport)
                self.assertEqual((code, err), (0, ""))
                self.assertEqual(out.splitlines()[0], expected_header)

    def test_pattern_controls_list_explicit_overrides_in_pinned_order(self):
        edits = {0: {"speed": 200}, 2: {"melody": None, "sub": None},
                 6: {"melody": 40}, 14: {"melody": None, "drums": None, "reverb": None}}
        pattern = _pattern(9, "Controls", [0], edits=edits, chord="Am")
        steps = pattern["steps"]
        steps[0]["bass"]["gate"] = 8
        steps[2]["melody"].update({"volume": 4, "tone": 11})
        steps[6]["melody"]["tone"] = 11
        steps[2]["sub"].update({"gate": 12, "volume": None, "tone": None})
        steps[14]["drums"].update({"gate": 7, "volume": 3})
        steps[14]["reverb"]["tone"] = 0
        transport = FakeTransport({"get_song": _song_envelope(patterns=[pattern])})
        code, out, err = run_cli(["pattern", "9"], transport)
        self.assertEqual((code, err), (0, ""))
        lines = out.splitlines()
        self.assertEqual(lines[0], "pattern 9 Controls | 16 steps | chord spans: 1 (loc 0)  chord: Am")
        self.assertEqual(
            lines[-1],
            "controls: melody step 2 tone=11 volume=4; melody step 6 tone=11; "
            "bass step 0 gate=8; sub step 2 gate=12; drums step 14 volume=3 gate=7; "
            "reverb step 14 tone=0",
        )
        self.assertEqual(lines[-2], "timing: 0 speed=200")
        self.assertEqual([(op, payload) for _ep, op, payload in transport.calls], [("get_song", {})])

    def test_pattern_unknown_id_is_not_found_after_the_one_read(self):
        # The pool is only known from get_song, so the one read every
        # pattern command makes happens first; the miss is then a
        # CLI-side not_found (exit 1) with no further API call.
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["pattern", "99"], transport)
        self.assertEqual(code, 1)
        self.assertEqual(out, "")
        self.assertEqual(err, "not_found: no pattern 99\n")
        self.assertEqual(
            [(op, payload) for _ep, op, payload in transport.calls],
            [("get_song", {})],
        )

    def test_pattern_unknown_id_json_mode_still_reports_on_stderr(self):
        transport = FakeTransport({"get_song": _song_envelope()})
        code, out, err = run_cli(["--json", "pattern", "99"], transport)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(err, "not_found: no pattern 99\n")

    def test_pattern_invalid_slices_are_usage_errors(self):
        cases = (
            ["pattern", "1", "--from", "5", "--to", "2"],
            ["pattern", "1", "--to", "16"],
            ["pattern", "1", "--from", "16"],
            ["pattern", "1", "--from", "-1"],
            ["pattern", "1", "--to", "-1"],
            ["pattern", "1", "--from", "x"],
            ["--json", "pattern", "1", "--to", "16"],
        )
        for argv in cases:
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": _song_envelope()})
                code, out, err = run_cli(argv, transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("usage:"), err)

    def test_pattern_bad_id_argument_is_a_usage_error(self):
        for argv in (["pattern"], ["pattern", "abc"]):
            with self.subTest(argv=argv):
                transport = FakeTransport({"get_song": _song_envelope()})
                code, out, err = run_cli(argv, transport)
                self.assertEqual(code, 2)
                self.assertEqual(out, "")
                self.assertTrue(err.startswith("usage:"), err)
                self.assertEqual(transport.calls, [])


if __name__ == "__main__":
    unittest.main()
