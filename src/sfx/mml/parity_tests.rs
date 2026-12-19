//! Parity tests: the SFX strict parser agrees with Pyxel's `Sound::set_mml`
//! acceptance, exact error strings, finite total duration, and normalized
//! event/state semantics.

use std::sync::PoisonError;

use pyxel::Sound;

use super::command::MmlCommand;
use super::duration::total_duration_sec;
use super::parse::parse_mml;
use super::regenerate::regenerate_voice;
use crate::sfx::grid::{GridCell, GridVoice};

fn pyxel_result(code: &str) -> Result<Option<f32>, String> {
    let sound = Sound::new();
    let mut sound = sound.lock().unwrap_or_else(PoisonError::into_inner);
    sound.set_mml(code)?;
    Ok(sound.total_seconds())
}

const VALID_CORPUS: &[&str] = &[
    "",
    "   ",
    "c4",
    "C",
    "t120 c4 d4 e4",
    "t120 q50 v90 k-3 y25 o3 l16 c4 r8 d2",
    "@env1{127, 10, 64} @vib1{24, 12, 100} @gli1{-100, 24} c4",
    "c#4 c+4 c-4",
    "T 120 r4 l8 c#4&d4",
    "T120 Q0 V0 V127 @0 @7 K-12 K12 Y-100 Y100 O-1 O9",
    "T120 Q80 V100 L4 c d e f g a b",
    "C 4",
    "C # 4",
    "C 4 .",
    "L 8 C D E",
    "L4. C",
    "C4 C8 C16 C32 C64 C192",
    "C1 C2 C4 C8 C12 C24 C48 C96 C192",
    "C4. C8. C16. C4.. C8..",
    "C4&8 C4&8&16 C4&4&4",
    "R4&8 R8.",
    "C4& D4",
    "c4& c4",
    "[c4 d4]2 e4",
    "[c4 d4] e4",
    "[[c4 d4]2 e4]2",
    "[c4&]2 c4",
    "[D E&] F",
    "[C&]2147483647 C",
    "@env1{127, 10, 64} @0 c4",
    "@ENV1{30, 20, 100, 50, 0} @VIB1{24, 12, 100} @GLI1{-100, 24} c4",
    "@GLI2{*, *} c4",
    "@vib0 @gli0 @env0 c4",
    "o4 c o5 c < c > c",
    "O9 B# O9 B+ O-1 C-",
    "T1 c4",
    "T2000000000 c4",
    "c4 T140 d4",
    "V50 T140",
    "R4 R8",
    "[c4]0",
];

const INVALID_CORPUS: &[&str] = &[
    "c4 zzz",
    "@ ENV1{1} c4",
    "[c4 d4",
    "c4 d4]",
    "]2",
    "T0 c4",
    "T-1 c4",
    "Q101 c4",
    "Q-1 c4",
    "q101 c4",
    "V128 c4",
    "V-1 c4",
    "v128 c4",
    "@-1 c4",
    "@ENV1{}",
    "@VIB1{1}",
    "@GLI1{1}",
    "@ENV1{127, 10, 64",
    "L191 c4",
    "O10 c4",
    "O-2 c4",
    "L5 c4",
    "L0 c4",
    "L193 c4",
    "C192. c4",
    "C4&",
    "C4& R4",
    "R4&",
    "R4& c4",
    "@0 {1}",
    "@ENV0{127, 10, 64}",
    "@ENV1{127, 10}",
    "@ENV1{127, 10, 128}",
    "@ENV1{128, 10, 64}",
    "@VIB0{24, 12, 100}",
    "@VIB1{24, 12}",
    "@GLI0{*, *}",
    "@GLI1{*, }",
    "O9 > c4",
    "O-1 < c4",
    "[c4]-1",
    "X1",
    "c4 [d4",
];

#[test]
fn parser_acceptance_and_exact_errors_match_pyxel() {
    for code in VALID_CORPUS {
        let pyxel = pyxel_result(code);
        let ours = parse_mml(code);
        assert!(
            pyxel.is_ok(),
            "fixture {code:?} must be Pyxel-valid: {pyxel:?}"
        );
        assert!(
            ours.is_ok(),
            "fixture {code:?} accepted by Pyxel but rejected: {ours:?}"
        );
    }
    for code in INVALID_CORPUS {
        let pyxel = pyxel_result(code).expect_err("fixture must be Pyxel-invalid");
        let ours = parse_mml(code).expect_err("parser must reject like Pyxel");
        assert_eq!(ours, pyxel, "exact error mismatch for {code:?}");
    }
}

#[test]
fn finite_total_seconds_matches_pyxel() {
    for code in VALID_CORPUS {
        let pyxel = pyxel_result(code).expect("valid");
        let commands = parse_mml(code).expect("valid");
        let ours = total_duration_sec(&commands);
        assert_eq!(ours, pyxel, "total seconds mismatch for {code:?}");
    }
}

#[test]
fn infinite_repeats_report_none_on_both_sides() {
    for code in ["[c4]0", "[c4]", "[c4&]0 c4", "[[c4]0]2", "[]"] {
        let pyxel = pyxel_result(code);
        let commands = parse_mml(code).expect("valid");
        assert_eq!(pyxel, Ok(None), "{code:?}");
        assert_eq!(total_duration_sec(&commands), None, "{code:?}");
    }
}

fn notes(commands: &[MmlCommand]) -> Vec<(u32, u32)> {
    commands
        .iter()
        .filter_map(|command| match command {
            MmlCommand::Note {
                midi_note,
                duration_ticks,
            } => Some((*midi_note, *duration_ticks)),
            _ => None,
        })
        .collect()
}

fn quantizes(commands: &[MmlCommand]) -> Vec<u32> {
    commands
        .iter()
        .filter_map(|command| match command {
            MmlCommand::Quantize { gate_percent } => Some(*gate_percent),
            _ => None,
        })
        .collect()
}

#[test]
fn normalized_event_and_gate_semantics_match_pyxel_fixtures() {
    assert_eq!(notes(&parse_mml("c4").unwrap()), [(60, 48)]);
    assert_eq!(notes(&parse_mml("C4&4&4").unwrap()), [(60, 144)]);
    assert_eq!(notes(&parse_mml("c4& c4").unwrap()), [(60, 96)]);
    assert_eq!(quantizes(&parse_mml("C4& D4").unwrap()), [80, 100, 80]);
    assert_eq!(quantizes(&parse_mml("Q50 C4& D4").unwrap()), [50, 100, 50]);
    assert_eq!(notes(&parse_mml("[c4&]2 c4").unwrap()), [(60, 144)]);
    assert_eq!(notes(&parse_mml("[c4]2 c4").unwrap()), [(60, 48), (60, 48)]);
    assert_eq!(
        notes(&parse_mml("L8 c d e").unwrap()),
        [(60, 24), (62, 24), (64, 24)]
    );
    assert_eq!(notes(&parse_mml("C4.").unwrap()), [(60, 72)]);
    assert_eq!(notes(&parse_mml("C4..").unwrap()), [(60, 84)]);
    assert_eq!(
        notes(&parse_mml("O-1 C O9 B").unwrap()),
        [(0, 48), (131, 48)]
    );
    assert_eq!(notes(&parse_mml("O9 B#").unwrap()), [(132, 48)]);
    assert_eq!(notes(&parse_mml("O9 B+").unwrap()), [(132, 48)]);
    assert_eq!(notes(&parse_mml("O-1 C-").unwrap()), [(0, 48)]);
    assert_eq!(
        notes(&parse_mml("C+ C# C-").unwrap()),
        [(61, 48), (61, 48), (59, 48)]
    );
    assert_eq!(
        notes(&parse_mml("O5 C > D < C").unwrap()),
        [(72, 48), (86, 48), (72, 48)]
    );
}

#[test]
fn regeneration_tracks_active_octave_across_command_snippets() {
    let voice = GridVoice {
        cells: vec![GridCell::Note(72), GridCell::Note(74)],
        commands: vec!["O5".to_owned(), String::new()],
        tail: String::new(),
    };
    assert_eq!(
        regenerate_voice(&voice, 48, 120),
        "T120 O5 C4 D4",
        "snippet O5 updates active octave so notes at O5 omit explicit O"
    );

    let voice = GridVoice {
        cells: vec![GridCell::Note(72)],
        commands: vec!["<".to_owned()],
        tail: String::new(),
    };
    assert_eq!(
        regenerate_voice(&voice, 48, 120),
        "T120 < O5 C4",
        "snippet < lowers active octave, forcing explicit O5 for the note"
    );

    let voice = GridVoice {
        cells: vec![GridCell::Note(64)],
        commands: vec!["O3 >".to_owned()],
        tail: String::new(),
    };
    assert_eq!(
        regenerate_voice(&voice, 48, 120),
        "T120 O3 > E4",
        "snippet O3 > ends at active octave 4 matching E4"
    );
}
