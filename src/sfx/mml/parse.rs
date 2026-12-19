//! Strict Pyxel MML parser matching pinned `pyxel-core` acceptance, errors and
//! normalized command semantics (including tie rules).

use super::command::{
    DEFAULT_LENGTH, DEFAULT_OCTAVE, DEFAULT_QUANTIZE, DEFAULT_TEMPO, DEFAULT_VOLUME, MmlCommand,
    TICKS_PER_QUARTER_NOTE, bpm_to_clocks_per_tick,
};
use super::parse_commands::{
    parse_envelope, parse_glide, parse_length_ticks, parse_note, parse_rest, parse_vibrato,
};
use super::ties::normalize_repeat_ties;
use super::token::{
    CharStream, ParseNumberError, RANGE_ALL, RANGE_GE0, RANGE_GE1, RANGE_OCTAVE, RANGE_QUANTIZE,
    RANGE_VOLUME, parse_command, parse_number, parse_string,
};

pub(crate) fn parse_mml(mml: &str) -> Result<Vec<MmlCommand>, String> {
    parse_mml_inner(mml, true)
}

fn parse_mml_inner(mml: &str, detect_repeat_ties: bool) -> Result<Vec<MmlCommand>, String> {
    let mut stream = CharStream::new(mml);
    let mut commands = Vec::new();
    let normalize_ties = detect_repeat_ties && mml.contains('&') && mml.contains('[');
    let mut crosses_repeat = false;
    let mut note_connections = Vec::new();
    let mut octave: i32 = DEFAULT_OCTAVE;
    let mut note_ticks: u32 = TICKS_PER_QUARTER_NOTE * 4 / DEFAULT_LENGTH;
    let mut quantize: u32 = DEFAULT_QUANTIZE;

    let mut is_tempo_set = false;
    let mut is_quantize_set = false;
    let mut is_tone_set = false;
    let mut is_volume_set = false;
    let mut is_transpose_set = false;
    let mut is_detune_set = false;
    let mut is_envelope_set = false;
    let mut is_vibrato_set = false;
    let mut is_glide_set = false;

    let mut connected_note: Option<u32> = None;
    let mut connected_gate_index: Option<usize> = None;
    let mut last_note_index: Option<usize> = None;
    let mut repeat_depth: u32 = 0;

    while stream.peek().is_some() {
        if let Some(bpm) = parse_command::<u32>(&mut stream, "T", RANGE_GE1)? {
            is_tempo_set = true;
            commands.push(MmlCommand::Tempo {
                bpm,
                clocks_per_tick: bpm_to_clocks_per_tick(bpm),
            });
        } else if let Some(gate_time) = parse_command::<u32>(&mut stream, "Q", RANGE_QUANTIZE)? {
            is_quantize_set = true;
            quantize = gate_time;
            commands.push(MmlCommand::Quantize {
                gate_percent: gate_time,
            });
        } else if let Some(vol) = parse_command::<u32>(&mut stream, "V", RANGE_VOLUME)? {
            is_volume_set = true;
            commands.push(MmlCommand::Volume { volume: vol });
        } else if let Some(semitones) = parse_command::<i32>(&mut stream, "K", RANGE_ALL)? {
            is_transpose_set = true;
            commands.push(MmlCommand::Transpose { semitones });
        } else if let Some(cents) = parse_command::<i32>(&mut stream, "Y", RANGE_ALL)? {
            is_detune_set = true;
            commands.push(MmlCommand::Detune { cents });
        } else if let Some(command) = parse_envelope(&mut stream)? {
            is_envelope_set = true;
            commands.push(command);
        } else if let Some(command) = parse_vibrato(&mut stream)? {
            is_vibrato_set = true;
            commands.push(command);
        } else if let Some(command) = parse_glide(&mut stream)? {
            is_glide_set = true;
            commands.push(command);
        } else if let Some(tone) = parse_command::<u32>(&mut stream, "@", RANGE_GE0)? {
            is_tone_set = true;
            commands.push(MmlCommand::Tone { tone });
        } else if let Some(value) = parse_command::<i32>(&mut stream, "O", RANGE_OCTAVE)? {
            octave = value;
        } else if parse_string(&mut stream, ">").is_ok() {
            if octave < RANGE_OCTAVE.1 {
                octave += 1;
            } else {
                return stream.fail(&format!("Octave exceeds maximum {octave}"));
            }
        } else if parse_string(&mut stream, "<").is_ok() {
            if octave > RANGE_OCTAVE.0 {
                octave -= 1;
            } else {
                return stream.fail(&format!("Octave is below minimum {octave}"));
            }
        } else if parse_string(&mut stream, "L").is_ok() {
            note_ticks = parse_length_ticks(&mut stream, note_ticks)?;
        } else if let Some((command, is_connected)) = parse_note(&mut stream, octave, note_ticks)? {
            if normalize_ties {
                connected_note = None;
            } else if let Some(prev_note) = connected_note.take() {
                if let MmlCommand::Note {
                    midi_note,
                    duration_ticks,
                } = &command
                {
                    if *midi_note == prev_note {
                        if let Some(index) = last_note_index {
                            if let MmlCommand::Note {
                                duration_ticks: prev_ticks,
                                ..
                            } = &mut commands[index]
                            {
                                *prev_ticks += *duration_ticks;
                            }
                        }
                        if is_connected {
                            connected_note = Some(prev_note);
                        } else if let Some(index) = connected_gate_index.take() {
                            commands[index] = MmlCommand::Quantize {
                                gate_percent: quantize,
                            };
                        } else if quantize != 100 {
                            if let Some(index) = last_note_index {
                                commands.insert(
                                    index,
                                    MmlCommand::Quantize {
                                        gate_percent: quantize,
                                    },
                                );
                                last_note_index = Some(index + 1);
                            }
                        }
                        continue;
                    }
                }
            }

            if !is_tempo_set {
                is_tempo_set = true;
                commands.push(MmlCommand::Tempo {
                    bpm: DEFAULT_TEMPO,
                    clocks_per_tick: bpm_to_clocks_per_tick(DEFAULT_TEMPO),
                });
            }
            if !is_quantize_set {
                is_quantize_set = true;
                commands.push(MmlCommand::Quantize {
                    gate_percent: DEFAULT_QUANTIZE,
                });
            }
            if !is_tone_set {
                is_tone_set = true;
                commands.push(MmlCommand::Tone { tone: 0 });
            }
            if !is_volume_set {
                is_volume_set = true;
                commands.push(MmlCommand::Volume {
                    volume: DEFAULT_VOLUME,
                });
            }
            if !is_transpose_set {
                is_transpose_set = true;
                commands.push(MmlCommand::Transpose { semitones: 0 });
            }
            if !is_detune_set {
                is_detune_set = true;
                commands.push(MmlCommand::Detune { cents: 0 });
            }
            if !is_envelope_set {
                is_envelope_set = true;
                commands.push(MmlCommand::Envelope { slot: 0 });
            }
            if !is_vibrato_set {
                is_vibrato_set = true;
                commands.push(MmlCommand::Vibrato { slot: 0 });
            }
            if !is_glide_set {
                is_glide_set = true;
                commands.push(MmlCommand::Glide { slot: 0 });
            }

            connected_gate_index = None;
            if !normalize_ties && (is_connected || quantize != 100) {
                if is_connected {
                    connected_gate_index = Some(commands.len());
                    commands.push(MmlCommand::Quantize { gate_percent: 100 });
                } else {
                    commands.push(MmlCommand::Quantize {
                        gate_percent: quantize,
                    });
                }
            }

            if is_connected {
                if let MmlCommand::Note { midi_note, .. } = &command {
                    connected_note = Some(*midi_note);
                }
            }
            if normalize_ties {
                note_connections.push((commands.len(), quantize, is_connected));
            }
            last_note_index = Some(commands.len());
            commands.push(command);
        } else if let Some(command) = parse_rest(&mut stream, note_ticks)? {
            if connected_note.is_some() {
                return stream.fail("Tie '&' is not followed by a note");
            }
            if !is_tempo_set {
                is_tempo_set = true;
                commands.push(MmlCommand::Tempo {
                    bpm: DEFAULT_TEMPO,
                    clocks_per_tick: bpm_to_clocks_per_tick(DEFAULT_TEMPO),
                });
            }
            commands.push(command);
            last_note_index = None;
        } else if parse_string(&mut stream, "[").is_ok() {
            crosses_repeat |= connected_note.is_some();
            repeat_depth += 1;
            commands.push(MmlCommand::RepeatStart);
        } else if parse_string(&mut stream, "]").is_ok() {
            crosses_repeat |= connected_note.is_some();
            if repeat_depth == 0 {
                return stream.fail("Repeat end ']' has no matching '['");
            }
            repeat_depth -= 1;
            let count = match parse_number::<u32>(&mut stream, "count", RANGE_GE0) {
                Ok(count) => count,
                Err(ParseNumberError::Missing(_)) => 0,
                Err(ParseNumberError::Invalid(error)) => return Err(error),
            };
            commands.push(MmlCommand::RepeatEnd { play_count: count });
        } else {
            let Some(character) = stream.peek() else {
                break;
            };
            return stream.fail(&format!("Unexpected character '{character}'"));
        }
    }

    if connected_note.is_some() {
        return stream.fail("Tie '&' is not followed by a note");
    }
    if repeat_depth > 0 {
        return stream.fail("Repeat start '[' has no matching ']'");
    }
    if normalize_ties && crosses_repeat {
        normalize_repeat_ties(commands, note_connections).map_err(|error| stream.error(&error))
    } else if normalize_ties {
        parse_mml_inner(mml, false)
    } else {
        Ok(commands)
    }
}
