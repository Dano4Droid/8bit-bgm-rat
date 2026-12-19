//! Source-level location of `T` tempo commands in validated MML text.
//!
//! Tempo editing must remove leading `T` commands and insert one shared
//! tempo while leaving every other character of the voice untouched, so the
//! scanner records byte spans instead of reserializing the whole voice. It
//! follows the same token order as the strict parser.

use super::command::DEFAULT_OCTAVE;
use super::parse_commands::{
    parse_envelope, parse_glide, parse_length_ticks, parse_note, parse_rest, parse_vibrato,
};
use super::token::{
    CharStream, ParseNumberError, RANGE_ALL, RANGE_GE0, RANGE_GE1, RANGE_OCTAVE, RANGE_QUANTIZE,
    RANGE_VOLUME, parse_command, parse_number, parse_string, skip_whitespace,
};

/// One `T<bpm>` command located in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TempoSpan {
    pub start: usize,
    pub end: usize,
    pub bpm: u32,
    /// Whether the command appears before the first Note/Rest event (always
    /// true in an eventless voice).
    pub before_first_event: bool,
}

/// Locate every `T` command in `input`, or fail like the strict parser.
pub(crate) fn tempo_spans(input: &str) -> Result<Vec<TempoSpan>, String> {
    let mut stream = CharStream::new(input);
    let mut octave = DEFAULT_OCTAVE;
    let mut note_ticks = 48;
    let mut seen_event = false;
    let mut spans = Vec::new();
    loop {
        skip_whitespace(&mut stream);
        if stream.peek().is_none() {
            break;
        }
        let start = stream.pos;
        if let Some(bpm) = parse_command::<u32>(&mut stream, "T", RANGE_GE1)? {
            spans.push(TempoSpan {
                start,
                end: stream.pos,
                bpm,
                before_first_event: !seen_event,
            });
            continue;
        }
        if parse_command::<u32>(&mut stream, "Q", RANGE_QUANTIZE)?.is_some() {
            continue;
        }
        if parse_command::<u32>(&mut stream, "V", RANGE_VOLUME)?.is_some() {
            continue;
        }
        if parse_command::<i32>(&mut stream, "K", RANGE_ALL)?.is_some() {
            continue;
        }
        if parse_command::<i32>(&mut stream, "Y", RANGE_ALL)?.is_some() {
            continue;
        }
        if parse_envelope(&mut stream)?.is_some() {
            continue;
        }
        if parse_vibrato(&mut stream)?.is_some() {
            continue;
        }
        if parse_glide(&mut stream)?.is_some() {
            continue;
        }
        if parse_command::<u32>(&mut stream, "@", RANGE_GE0)?.is_some() {
            continue;
        }
        if let Some(value) = parse_command::<i32>(&mut stream, "O", RANGE_OCTAVE)? {
            octave = value;
            continue;
        }
        if parse_string(&mut stream, ">").is_ok() {
            if octave < RANGE_OCTAVE.1 {
                octave += 1;
            }
            continue;
        }
        if parse_string(&mut stream, "<").is_ok() {
            if octave > RANGE_OCTAVE.0 {
                octave -= 1;
            }
            continue;
        }
        if parse_string(&mut stream, "L").is_ok() {
            note_ticks = parse_length_ticks(&mut stream, note_ticks)?;
            continue;
        }
        if parse_note(&mut stream, octave, note_ticks)?.is_some() {
            seen_event = true;
            continue;
        }
        if parse_rest(&mut stream, note_ticks)?.is_some() {
            seen_event = true;
            continue;
        }
        if parse_string(&mut stream, "[").is_ok() {
            continue;
        }
        if parse_string(&mut stream, "]").is_ok() {
            match parse_number::<u32>(&mut stream, "count", RANGE_GE0) {
                Ok(_) | Err(ParseNumberError::Missing(_)) => {}
                Err(ParseNumberError::Invalid(error)) => return Err(error),
            }
            continue;
        }
        let Some(character) = stream.peek() else {
            break;
        };
        return stream.fail(&format!("Unexpected character '{character}'"));
    }
    Ok(spans)
}

/// Remove the given spans from `input`, trimming whitespace only at the cuts
/// and joining the kept pieces with a single space.
pub(crate) fn remove_spans(input: &str, spans: &[TempoSpan]) -> String {
    let mut kept = String::new();
    let mut cursor = 0usize;
    for span in spans {
        if span.start < cursor || span.end > input.len() {
            continue;
        }
        append_piece(&mut kept, &input[cursor..span.start]);
        cursor = span.end;
    }
    append_piece(&mut kept, &input[cursor..]);
    kept
}

fn append_piece(kept: &mut String, piece: &str) {
    let trimmed = piece.trim();
    if trimmed.is_empty() {
        return;
    }
    if !kept.is_empty() {
        kept.push(' ');
    }
    kept.push_str(trimmed);
}
