//! Strict validation of one free-text Pyxel state-command snippet used by
//! command cells and voice-end tails.
//!
//! Accepts `T` (when allowed by the caller), `Q`, `V`, `@`, `O`, `<`, `>`,
//! `K`, `Y` and the `@ENV`/`@VIB`/`@GLI` select and brace-definition forms.
//! Notes, rests, repeats and `L` timing defaults are rejected; all token
//! parsing reuses the strict Pyxel-grammar readers so ranges, braces,
//! case-insensitivity and whitespace match Pyxel exactly.

use super::command::MmlCommand;
use super::parse_commands::{parse_envelope, parse_glide, parse_vibrato};
use super::token::{
    CharStream, RANGE_ALL, RANGE_GE0, RANGE_GE1, RANGE_OCTAVE, RANGE_QUANTIZE, RANGE_VOLUME,
    parse_command, parse_string, skip_whitespace,
};

/// Parse one command snippet, rejecting anything outside the state-command
/// set. `allow_tempo` controls whether `T` is accepted.
pub(crate) fn parse_snippet(input: &str, allow_tempo: bool) -> Result<Vec<MmlCommand>, String> {
    let mut stream = CharStream::new(input);
    let mut commands = Vec::new();
    loop {
        skip_whitespace(&mut stream);
        let Some(character) = stream.peek() else {
            break;
        };
        if let Some(bpm) = parse_command::<u32>(&mut stream, "T", RANGE_GE1)? {
            if !allow_tempo {
                return stream.fail("tempo T is not allowed in this command cell");
            }
            commands.push(MmlCommand::Tempo {
                bpm,
                clocks_per_tick: super::command::bpm_to_clocks_per_tick(bpm),
            });
            continue;
        }
        if let Some(gate) = parse_command::<u32>(&mut stream, "Q", RANGE_QUANTIZE)? {
            commands.push(MmlCommand::Quantize { gate_percent: gate });
            continue;
        }
        if let Some(volume) = parse_command::<u32>(&mut stream, "V", RANGE_VOLUME)? {
            commands.push(MmlCommand::Volume { volume });
            continue;
        }
        if let Some(semitones) = parse_command::<i32>(&mut stream, "K", RANGE_ALL)? {
            commands.push(MmlCommand::Transpose { semitones });
            continue;
        }
        if let Some(cents) = parse_command::<i32>(&mut stream, "Y", RANGE_ALL)? {
            commands.push(MmlCommand::Detune { cents });
            continue;
        }
        if let Some(command) = parse_envelope(&mut stream)? {
            commands.push(command);
            continue;
        }
        if let Some(command) = parse_vibrato(&mut stream)? {
            commands.push(command);
            continue;
        }
        if let Some(command) = parse_glide(&mut stream)? {
            commands.push(command);
            continue;
        }
        if let Some(tone) = parse_command::<u32>(&mut stream, "@", RANGE_GE0)? {
            commands.push(MmlCommand::Tone { tone });
            continue;
        }
        if parse_command::<i32>(&mut stream, "O", RANGE_OCTAVE)?.is_some() {
            continue;
        }
        if parse_string(&mut stream, ">").is_ok() || parse_string(&mut stream, "<").is_ok() {
            continue;
        }
        if parse_string(&mut stream, "L").is_ok() {
            return stream.fail("L timing defaults are not allowed in a command cell");
        }
        if parse_string(&mut stream, "[").is_ok() || parse_string(&mut stream, "]").is_ok() {
            return stream.fail("repeats are not allowed in a command cell");
        }
        match character.to_ascii_uppercase() {
            'C' | 'D' | 'E' | 'F' | 'G' | 'A' | 'B' => {
                return stream.fail("notes are not allowed in a command cell");
            }
            'R' => return stream.fail("rests are not allowed in a command cell"),
            _ => return stream.fail(&format!("Unexpected character '{character}'")),
        }
    }
    Ok(commands)
}

/// The last `T` BPM in a validated command snippet, if any.
pub(crate) fn snippet_tempo(snippet: &str) -> Result<Option<u32>, String> {
    let commands = parse_snippet(snippet, true)?;
    let tempo = commands.iter().rev().find_map(|command| match command {
        MmlCommand::Tempo { bpm, .. } => Some(*bpm),
        _ => None,
    });
    Ok(tempo)
}
