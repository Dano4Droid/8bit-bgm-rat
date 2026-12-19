//! Canonical token serialization for Pyxel MML command snippets, notes and
//! exact tick durations (never quantizing).

use std::sync::LazyLock;

use super::command::{MmlCommand, WHOLE_NOTE_TICKS};

/// Canonical text for one state or tempo command; `None` for timeline events.
pub(crate) fn command_token(command: &MmlCommand) -> Option<String> {
    Some(match command {
        MmlCommand::Tempo { bpm, .. } => format!("T{bpm}"),
        MmlCommand::Quantize { gate_percent } => format!("Q{gate_percent}"),
        MmlCommand::Tone { tone } => format!("@{tone}"),
        MmlCommand::Volume { volume } => format!("V{volume}"),
        MmlCommand::Transpose { semitones } => format!("K{semitones}"),
        MmlCommand::Detune { cents } => format!("Y{cents}"),
        MmlCommand::Envelope { slot } => format!("@ENV{slot}"),
        MmlCommand::EnvelopeSet {
            slot,
            initial_volume,
            segments,
        } => {
            let mut text = format!("@ENV{slot}{{{initial_volume}");
            for (duration, volume) in segments {
                text.push_str(&format!(",{duration},{volume}"));
            }
            text.push('}');
            text
        }
        MmlCommand::Vibrato { slot } => format!("@VIB{slot}"),
        MmlCommand::VibratoSet {
            slot,
            delay_ticks,
            period_ticks,
            depth_cents,
        } => format!("@VIB{slot}{{{delay_ticks},{period_ticks},{depth_cents}}}"),
        MmlCommand::Glide { slot } => format!("@GLI{slot}"),
        MmlCommand::GlideSet {
            slot,
            offset_cents,
            duration_ticks,
        } => {
            let offset = offset_cents.map_or_else(|| "*".to_owned(), |value| value.to_string());
            let duration = duration_ticks.map_or_else(|| "*".to_owned(), |value| value.to_string());
            format!("@GLI{slot}{{{offset},{duration}}}")
        }
        MmlCommand::Note { .. }
        | MmlCommand::Rest { .. }
        | MmlCommand::SustainedNote { .. }
        | MmlCommand::Sequence { .. }
        | MmlCommand::RepeatStart
        | MmlCommand::RepeatEnd { .. } => return None,
    })
}

/// Written pitch 0..=132 as `(octave, letter, accidental)`. Pitch 132 is the
/// only out-of-octave value and canonicalizes to `O9 B#`.
pub(crate) fn pitch_parts(pitch: u32) -> Option<(i32, char, Option<char>)> {
    if pitch > 132 {
        return None;
    }
    if pitch == 132 {
        return Some((9, 'B', Some('#')));
    }
    let octave = (pitch / 12) as i32 - 1;
    let semitone = pitch % 12;
    let (letter, accidental) = match semitone {
        0 => ('C', None),
        1 => ('C', Some('#')),
        2 => ('D', None),
        3 => ('D', Some('#')),
        4 => ('E', None),
        5 => ('F', None),
        6 => ('F', Some('#')),
        7 => ('G', None),
        8 => ('G', Some('#')),
        9 => ('A', None),
        10 => ('A', Some('#')),
        _ => ('B', None),
    };
    Some((octave, letter, accidental))
}

/// Canonical display spelling, e.g. `C4`, `C#-1`, `B#9`.
pub(crate) fn display_pitch(pitch: u32) -> Option<String> {
    let (octave, letter, accidental) = pitch_parts(pitch)?;
    let accidental = accidental.map_or(String::new(), |value| value.to_string());
    Some(format!("{letter}{accidental}{octave}"))
}

struct DurationToken {
    ticks: u64,
    suffix: String,
}

fn duration_tokens() -> &'static Vec<DurationToken> {
    static TOKENS: LazyLock<Vec<DurationToken>> = LazyLock::new(|| {
        let mut best: Vec<(u64, String)> = Vec::new();
        for len in 1..=WHOLE_NOTE_TICKS {
            if !WHOLE_NOTE_TICKS.is_multiple_of(len) {
                continue;
            }
            let base = u64::from(WHOLE_NOTE_TICKS / len);
            let mut ticks = base;
            let mut dots = 0usize;
            let mut insert = |value: u64, dots: usize| {
                let suffix = format!("{len}{}", ".".repeat(dots));
                match best.iter_mut().find(|(existing, _)| *existing == value) {
                    Some((_, current)) => {
                        if (suffix.len(), &suffix) < (current.len(), current) {
                            *current = suffix;
                        }
                    }
                    None => best.push((value, suffix)),
                }
            };
            insert(ticks, dots);
            let mut dot_ticks = base;
            while dot_ticks.is_multiple_of(2) {
                dot_ticks /= 2;
                if dot_ticks == 0 {
                    break;
                }
                ticks += dot_ticks;
                dots += 1;
                insert(ticks, dots);
            }
        }
        let mut tokens: Vec<DurationToken> = best
            .into_iter()
            .map(|(ticks, suffix)| DurationToken { ticks, suffix })
            .collect();
        tokens.sort_by(|left, right| right.ticks.cmp(&left.ticks));
        tokens
    });
    &TOKENS
}

/// Exact Pyxel length token(s) for `ticks`, joined with numeric `&`
/// extensions when no single length/dot token is exact.
pub(crate) fn duration_suffix(ticks: u64) -> String {
    assert!(ticks > 0, "durations are positive");
    let tokens = duration_tokens();
    if let Some(token) = tokens.iter().find(|token| token.ticks == ticks) {
        return token.suffix.clone();
    }
    let mut remaining = ticks;
    let mut parts = Vec::new();
    while remaining > 0 {
        let token = tokens
            .iter()
            .find(|token| token.ticks <= remaining)
            .expect("token value 1 always exists");
        parts.push(token.suffix.clone());
        remaining -= token.ticks;
    }
    parts.join("&")
}

/// Update the active octave while emitting a state-command snippet verbatim.
/// Recognizes `O<n>` and `<`/`>` commands (the only octave-state tokens).
pub(crate) fn apply_octave_commands(snippet: &str, active_octave: &mut i32) {
    let bytes = snippet.as_bytes();
    let mut index = 0;
    let skip_spaces = |index: &mut usize| {
        while *index < bytes.len() && (bytes[*index] as char).is_whitespace() {
            *index += 1;
        }
    };
    while index < bytes.len() {
        let character = bytes[index] as char;
        match character {
            '<' => {
                *active_octave -= 1;
                index += 1;
            }
            '>' => {
                *active_octave += 1;
                index += 1;
            }
            'o' | 'O' => {
                index += 1;
                skip_spaces(&mut index);
                let start = index;
                if index < bytes.len() && bytes[index] == b'-' {
                    index += 1;
                }
                while index < bytes.len() && (bytes[index] as char).is_ascii_digit() {
                    index += 1;
                }
                if let Ok(value) = snippet[start..index].parse::<i32>() {
                    *active_octave = value;
                }
            }
            _ => index += 1,
        }
    }
}
