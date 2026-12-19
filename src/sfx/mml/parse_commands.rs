//! Individual command readers matching pinned `pyxel-core` token behavior.

use super::command::{MmlCommand, WHOLE_NOTE_TICKS};
use super::token::{
    CharStream, RANGE_ALL, RANGE_GE0, RANGE_LENGTH, RANGE_VOLUME, expect_number, expect_string,
    parse_command, parse_string,
};

pub(crate) fn parse_length_ticks(stream: &mut CharStream, note_ticks: u32) -> Result<u32, String> {
    let mut note_ticks = note_ticks;
    super::token::skip_whitespace(stream);
    if stream.peek().is_some_and(|c| c.is_ascii_digit()) {
        let len: u32 = expect_number(stream, "Note length", RANGE_LENGTH)?;
        if WHOLE_NOTE_TICKS.is_multiple_of(len) {
            note_ticks = WHOLE_NOTE_TICKS / len;
        } else {
            return stream.fail(&format!("Invalid note length '{len}'"));
        }
    }

    let mut dot_ticks = note_ticks;
    while parse_string(stream, ".").is_ok() {
        if dot_ticks.is_multiple_of(2) {
            dot_ticks /= 2;
            note_ticks += dot_ticks;
        } else {
            return stream.fail("Cannot apply dot to this note length");
        }
    }
    Ok(note_ticks)
}

pub(crate) fn parse_note(
    stream: &mut CharStream,
    octave: i32,
    note_ticks: u32,
) -> Result<Option<(MmlCommand, bool)>, String> {
    super::token::skip_whitespace(stream);
    let semitone = match stream.peek().map(|c| c.to_ascii_uppercase()) {
        Some(character) => match character {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return Ok(None),
        },
        None => return Ok(None),
    };
    stream.advance();

    let midi_note = ((octave + 1) * 12 + semitone) as u32;
    let midi_note = if parse_string(stream, "#").is_ok() || parse_string(stream, "+").is_ok() {
        midi_note + 1
    } else if parse_string(stream, "-").is_ok() {
        midi_note.saturating_sub(1)
    } else {
        midi_note
    };

    let mut duration_ticks = parse_length_ticks(stream, note_ticks)?;
    let mut is_connected = false;
    while parse_string(stream, "&").is_ok() {
        super::token::skip_whitespace(stream);
        if stream.peek().is_some_and(|c| c.is_ascii_digit()) {
            duration_ticks += parse_length_ticks(stream, note_ticks)?;
        } else {
            is_connected = true;
            break;
        }
    }

    Ok(Some((
        MmlCommand::Note {
            midi_note,
            duration_ticks,
        },
        is_connected,
    )))
}

pub(crate) fn parse_rest(
    stream: &mut CharStream,
    note_ticks: u32,
) -> Result<Option<MmlCommand>, String> {
    if parse_string(stream, "R").is_err() {
        return Ok(None);
    }

    let mut duration_ticks = parse_length_ticks(stream, note_ticks)?;
    while parse_string(stream, "&").is_ok() {
        super::token::skip_whitespace(stream);
        if !stream.peek().is_some_and(|c| c.is_ascii_digit()) {
            return stream.fail("Tie '&' after a rest requires a length");
        }
        duration_ticks += parse_length_ticks(stream, note_ticks)?;
    }

    Ok(Some(MmlCommand::Rest { duration_ticks }))
}

pub(crate) fn parse_envelope(stream: &mut CharStream) -> Result<Option<MmlCommand>, String> {
    let Some(slot) = parse_command(stream, "@ENV", RANGE_GE0)? else {
        return Ok(None);
    };
    if parse_string(stream, "{").is_err() {
        return Ok(Some(MmlCommand::Envelope { slot }));
    }
    if slot == 0 {
        return stream.fail("Envelope slot 0 is reserved for disable");
    }
    let initial_volume = expect_number(stream, "init_vol", RANGE_VOLUME)?;
    let mut segments = Vec::new();
    while parse_string(stream, "}").is_err() {
        expect_string(stream, ",")?;
        let dur_ticks = expect_number(stream, "dur_ticks", RANGE_GE0)?;
        expect_string(stream, ",")?;
        let vol = expect_number(stream, "vol", RANGE_VOLUME)?;
        segments.push((dur_ticks, vol));
    }
    Ok(Some(MmlCommand::EnvelopeSet {
        slot,
        initial_volume,
        segments,
    }))
}

pub(crate) fn parse_vibrato(stream: &mut CharStream) -> Result<Option<MmlCommand>, String> {
    let Some(slot) = parse_command(stream, "@VIB", RANGE_GE0)? else {
        return Ok(None);
    };
    if parse_string(stream, "{").is_err() {
        return Ok(Some(MmlCommand::Vibrato { slot }));
    }
    if slot == 0 {
        return stream.fail("Vibrato slot 0 is reserved for disable");
    }
    let delay_ticks = expect_number(stream, "delay_ticks", RANGE_GE0)?;
    expect_string(stream, ",")?;
    let period_ticks = expect_number(stream, "period_ticks", RANGE_GE0)?;
    expect_string(stream, ",")?;
    let depth_cents = expect_number(stream, "depth_cents", RANGE_ALL)?;
    expect_string(stream, "}")?;
    Ok(Some(MmlCommand::VibratoSet {
        slot,
        delay_ticks,
        period_ticks,
        depth_cents,
    }))
}

pub(crate) fn parse_glide(stream: &mut CharStream) -> Result<Option<MmlCommand>, String> {
    let Some(slot) = parse_command(stream, "@GLI", RANGE_GE0)? else {
        return Ok(None);
    };
    if parse_string(stream, "{").is_err() {
        return Ok(Some(MmlCommand::Glide { slot }));
    }
    if slot == 0 {
        return stream.fail("Glide slot 0 is reserved for disable");
    }
    let offset_cents = if parse_string(stream, "*").is_ok() {
        None
    } else {
        Some(expect_number(stream, "offset_cents", RANGE_ALL)?)
    };
    expect_string(stream, ",")?;
    let duration_ticks = if parse_string(stream, "*").is_ok() {
        None
    } else {
        Some(expect_number(stream, "dur_ticks", RANGE_GE0)?)
    };
    expect_string(stream, "}")?;
    Ok(Some(MmlCommand::GlideSet {
        slot,
        offset_cents,
        duration_ticks,
    }))
}
