//! Canonical regeneration from grid state to exact Pyxel MML text.
//!
//! Emits one leading shared `T<bpm>` when a voice has output, every row
//! command snippet verbatim, explicit `O<octave>` only when the active octave
//! differs from an absolute note cell, and exact length tokens (never
//! quantizing).

use crate::sfx::grid::{GridCell, GridVoice};

use super::command::DEFAULT_OCTAVE;
use super::serialize::{apply_octave_commands, duration_suffix, pitch_parts};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effective {
    Rest,
    Note(u8),
}

/// Regenerate one voice's canonical MML, or an empty string when it has no
/// output at all (an eventless voice with an empty tail).
pub(crate) fn regenerate_voice(voice: &GridVoice, row_ticks: u32, tempo: u32) -> String {
    let body = serialize_body(voice, u64::from(row_ticks));
    if body.is_empty() {
        return String::new();
    }
    format!("T{tempo} {body}")
}

fn serialize_body(voice: &GridVoice, row_ticks: u64) -> String {
    if voice.cells.is_empty() {
        return voice.tail.trim().to_owned();
    }
    let mut pieces: Vec<String> = Vec::new();
    let mut active_octave = DEFAULT_OCTAVE;
    let mut effective: Option<Effective> = None;
    let mut segment: Option<(usize, Effective)> = None;

    for row in 0..voice.cells.len() {
        let cell = voice.cells[row];
        let command = voice.commands.get(row).map_or("", String::as_str).trim();
        let segment_started_before = segment.is_some_and(|(start, _)| start < row);
        if segment_started_before && matches!(cell, GridCell::Note(_) | GridCell::Rest) {
            close_segment(
                segment.take().unwrap(),
                row,
                row_ticks,
                &mut pieces,
                &mut active_octave,
            );
        }
        if segment.is_some_and(|(start, _)| start < row) && !command.is_empty() {
            close_segment(
                segment.take().unwrap(),
                row,
                row_ticks,
                &mut pieces,
                &mut active_octave,
            );
        }
        if !command.is_empty() {
            pieces.push(command.to_owned());
            apply_octave_commands(command, &mut active_octave);
        }
        match cell {
            GridCell::Note(pitch) => {
                let kind = Effective::Note(pitch);
                effective = Some(kind);
                segment = Some((row, kind));
            }
            GridCell::Rest => {
                effective = Some(Effective::Rest);
                segment = Some((row, Effective::Rest));
            }
            GridCell::Hold => match effective {
                None => {
                    effective = Some(Effective::Rest);
                    segment = Some((row, Effective::Rest));
                }
                Some(kind) if segment.is_none() => {
                    segment = Some((row, kind));
                }
                Some(_) => {}
            },
        }
    }
    if let Some(open) = segment {
        close_segment(
            open,
            voice.cells.len(),
            row_ticks,
            &mut pieces,
            &mut active_octave,
        );
    }
    let tail = voice.tail.trim();
    if !tail.is_empty() {
        pieces.push(tail.to_owned());
    }
    pieces.join(" ")
}

fn close_segment(
    (start, kind): (usize, Effective),
    end_row: usize,
    row_ticks: u64,
    pieces: &mut Vec<String>,
    active_octave: &mut i32,
) {
    let rows = end_row.saturating_sub(start) as u64;
    if rows == 0 {
        return;
    }
    let suffix = duration_suffix(rows * row_ticks);
    match kind {
        Effective::Rest => pieces.push(format!("R{suffix}")),
        Effective::Note(pitch) => {
            let Some((octave, letter, accidental)) = pitch_parts(u32::from(pitch)) else {
                return;
            };
            if *active_octave != octave {
                pieces.push(format!("O{octave}"));
                *active_octave = octave;
            }
            let accidental = accidental.map_or(String::new(), |value| value.to_string());
            pieces.push(format!("{letter}{accidental}{suffix}"));
        }
    }
}
