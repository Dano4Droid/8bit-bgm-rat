#!/usr/bin/env python3
"""Regenerate ``compile_expected.json`` from the real source ``sounds.compile``.

Provenance for the parity fixture: this script translates the model-format
``compile_song.json`` into the row lists ``8bit-bgm-generator/src/sounds.py`` expects,
then calls that module's ``compile``. The Rust test never runs Python.

Usage (from the repository root):

    python tests/fixtures/generate_compile_expected.py \
        --source /path/to/8bit-bgm-generator/src

``--source`` defaults to ``$BGM_GENERATOR_SRC`` or the sibling checkout path.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def channel_lanes(layout: dict) -> list[str]:
    """The four channel lanes in compiled order: melody, bass, then optional lanes."""
    lanes = ["melody", "bass"]
    for lane in ("sub", "drums", "reverb"):
        if layout.get(lane):
            lanes.append(lane)
    return lanes


def build_rows(song: dict, tone_index: dict[int, int]) -> list[list]:
    generator = song["generator"]
    patterns = {pattern["id"]: pattern for pattern in song["patterns"]}

    speed = generator["speed"]
    step_den = generator["step"]
    rows: list[list] = []

    for pattern_id in song["arrangement"]:
        pattern = patterns[pattern_id]
        layout = pattern.get("layout") or generator["layout"]
        lanes = channel_lanes(layout)
        for index, step in enumerate(pattern["steps"]):
            if step.get("speed") is not None:
                speed = step["speed"]
            if step.get("step") is not None:
                step_den = step["step"]

            row = [None] * 19
            # sounds.compile starts at speed 240 / note_len 48; pin the song defaults
            # on the first row exactly as generator.py's setup row does.
            if not rows or step.get("speed") is not None:
                row[0] = speed
            if not rows or step.get("step") is not None:
                row[2] = 48 // step_den

            for channel in range(4):
                base = 3 + channel * 4
                if channel >= len(lanes):
                    row[base + 3] = -1
                    continue
                lane = step[lanes[channel]]
                if lane.get("tone") is not None:
                    row[base] = tone_index[lane["tone"]]
                if lane.get("volume") is not None:
                    row[base + 1] = lane["volume"]
                if lane.get("gate") is not None:
                    row[base + 2] = lane["gate"]
                row[base + 3] = lane.get("note")
            rows.append(row)
    return rows


def python_tones(song: dict) -> tuple[list[dict], dict[int, int]]:
    tones = song["libraries"]["tones"]
    return tones, {tone["id"]: index for index, tone in enumerate(tones)}


def python_patterns(song: dict) -> list[dict]:
    patterns = []
    for instrument in song["libraries"]["instruments"]:
        patterns.append(
            {
                "key": ":" + format(instrument["key"], "x"),
                "notes": instrument["notes"],
                "wave": instrument["wave"],
                "decay": instrument["decay"],
                "sustain": instrument["sustain"],
                "velocity": instrument["velocity"],
            }
        )
    return patterns


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--source",
        default=os.environ.get(
            "BGM_GENERATOR_SRC",
            str(HERE / ".." / ".." / ".." / ".." / "8bit-bgm-generator" / "src"),
        ),
    )
    args = parser.parse_args()
    sys.path.insert(0, str(Path(args.source).resolve()))
    import sounds  # noqa: E402  (import needs the source path)

    song = json.loads((HERE / "compile_song.json").read_text(encoding="utf-8"))
    tones, tone_index = python_tones(song)
    rows = build_rows(song, tone_index)
    music = sounds.compile(rows, tones, python_patterns(song))
    (HERE / "compile_expected.json").write_text(
        json.dumps(music, indent=2) + "\n", encoding="utf-8"
    )
    print(f"wrote {HERE / 'compile_expected.json'} ({len(rows)} rows)")


if __name__ == "__main__":
    main()
