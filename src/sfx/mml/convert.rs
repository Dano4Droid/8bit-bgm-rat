//! Exact conversion from parsed Pyxel MML into per-voice timeline data.
//!
//! Expands positive repeats, refuses infinite/unbounded repeats, resolves
//! lengths/ties/legato gate state, lifts leading tempo, and records state
//! commands at their boundary ticks.

use super::command::{DEFAULT_QUANTIZE, DEFAULT_TEMPO, DEFAULT_VOLUME, MmlCommand};
use super::parse::parse_mml;
use super::serialize::command_token;

const MAX_EXPANDED_COMMANDS: usize = 1_000_000;
const INFINITE_REASON: &str = "infinite repeat cannot be converted to grid";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EventKind {
    Note(u32),
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConvertedEvent {
    pub start_tick: u64,
    pub ticks: u64,
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TokenAtTick {
    pub tick: u64,
    pub text: String,
}

/// One voice resolved onto an exact tick timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConvertedVoice {
    /// Effective start tempo in BPM (leading `T`, or last `T` when eventless).
    pub effective_tempo: u32,
    /// Whether the source text is non-empty/non-whitespace (content voice).
    pub content: bool,
    /// Whether the voice has any Note/Rest event.
    pub has_events: bool,
    pub total_ticks: u64,
    /// Event boundaries (starts and ends) used for resolution GCD.
    pub boundaries: Vec<u64>,
    pub events: Vec<ConvertedEvent>,
    /// Canonical state command tokens placed at boundary ticks (excluding
    /// lifted leading tempo).
    pub tokens: Vec<TokenAtTick>,
    /// Whether a `T` command appeared after the first event.
    pub has_post_event_tempo: bool,
}

struct VoiceWalk {
    tick: u64,
    seen_event: bool,
    leading_tempo: Option<u32>,
    last_tempo: Option<u32>,
    current_tempo: u32,
    gate: u32,
    tone: u32,
    volume: u32,
    transpose: i32,
    detune: i32,
    envelope: u32,
    vibrato: u32,
    glide: u32,
    events: Vec<ConvertedEvent>,
    boundaries: Vec<u64>,
    tokens: Vec<TokenAtTick>,
    has_post_event_tempo: bool,
}

impl VoiceWalk {
    fn new() -> Self {
        Self {
            tick: 0,
            seen_event: false,
            leading_tempo: None,
            last_tempo: None,
            current_tempo: DEFAULT_TEMPO,
            gate: DEFAULT_QUANTIZE,
            tone: 0,
            volume: DEFAULT_VOLUME,
            transpose: 0,
            detune: 0,
            envelope: 0,
            vibrato: 0,
            glide: 0,
            events: Vec::new(),
            boundaries: Vec::new(),
            tokens: Vec::new(),
            has_post_event_tempo: false,
        }
    }

    fn token(&mut self, text: String) {
        self.tokens.push(TokenAtTick {
            tick: self.tick,
            text,
        });
    }

    fn event(&mut self, ticks: u64, kind: EventKind) -> Result<(), String> {
        self.seen_event = true;
        let start = self.tick;
        let end = start
            .checked_add(ticks)
            .ok_or_else(|| "event duration overflows grid ticks".to_owned())?;
        if end == start {
            return Err("zero-length event cannot be represented".to_owned());
        }
        self.events.push(ConvertedEvent {
            start_tick: start,
            ticks,
            kind,
        });
        self.boundaries.push(start);
        self.boundaries.push(end);
        self.tick = end;
        Ok(())
    }
}

/// Parse one voice with the strict parser and convert it to exact timeline
/// data, or return a per-voice refusal reason.
pub(crate) fn convert_voice(text: &str) -> Result<ConvertedVoice, String> {
    let commands = parse_mml(text).map_err(|error| format!("parser disagreement: {error}"))?;
    let mut expanded = Vec::new();
    expand_commands(&commands, &mut expanded)?;
    let mut walk = VoiceWalk::new();
    for command in expanded {
        walk_command(&mut walk, command)?;
    }
    let effective_tempo = if walk.seen_event {
        walk.leading_tempo.unwrap_or(DEFAULT_TEMPO)
    } else {
        walk.last_tempo.unwrap_or(DEFAULT_TEMPO)
    };
    Ok(ConvertedVoice {
        effective_tempo,
        content: !text.trim().is_empty(),
        has_events: walk.seen_event,
        total_ticks: walk.tick,
        boundaries: walk.boundaries,
        events: walk.events,
        tokens: walk.tokens,
        has_post_event_tempo: walk.has_post_event_tempo,
    })
}

fn walk_command(walk: &mut VoiceWalk, command: MmlCommand) -> Result<(), String> {
    match command {
        MmlCommand::Tempo { bpm, .. } => {
            walk.last_tempo = Some(bpm);
            if walk.seen_event {
                walk.has_post_event_tempo = true;
                if bpm != walk.current_tempo {
                    walk.current_tempo = bpm;
                    walk.token(format!("T{bpm}"));
                }
            } else {
                walk.leading_tempo = Some(bpm);
                walk.current_tempo = bpm;
            }
        }
        MmlCommand::Quantize { gate_percent } => {
            if gate_percent != walk.gate {
                walk.gate = gate_percent;
                walk.token(format!("Q{gate_percent}"));
            }
        }
        MmlCommand::Tone { tone } => {
            if tone != walk.tone {
                walk.tone = tone;
                walk.token(format!("@{tone}"));
            }
        }
        MmlCommand::Volume { volume } => {
            if volume != walk.volume {
                walk.volume = volume;
                walk.token(format!("V{volume}"));
            }
        }
        MmlCommand::Transpose { semitones } => {
            if semitones != walk.transpose {
                walk.transpose = semitones;
                walk.token(format!("K{semitones}"));
            }
        }
        MmlCommand::Detune { cents } => {
            if cents != walk.detune {
                walk.detune = cents;
                walk.token(format!("Y{cents}"));
            }
        }
        MmlCommand::Envelope { slot } => {
            if slot != walk.envelope {
                walk.envelope = slot;
                walk.token(format!("@ENV{slot}"));
            }
        }
        MmlCommand::EnvelopeSet { slot, .. } => {
            walk.envelope = slot;
            walk.token(command_token(&command).expect("state token"));
        }
        MmlCommand::Vibrato { slot } => {
            if slot != walk.vibrato {
                walk.vibrato = slot;
                walk.token(format!("@VIB{slot}"));
            }
        }
        MmlCommand::VibratoSet { slot, .. } => {
            walk.vibrato = slot;
            walk.token(command_token(&command).expect("state token"));
        }
        MmlCommand::Glide { slot } => {
            if slot != walk.glide {
                walk.glide = slot;
                walk.token(format!("@GLI{slot}"));
            }
        }
        MmlCommand::GlideSet { slot, .. } => {
            walk.glide = slot;
            walk.token(command_token(&command).expect("state token"));
        }
        MmlCommand::Note {
            midi_note,
            duration_ticks,
        } => {
            check_pitch(midi_note)?;
            walk.event(u64::from(duration_ticks), EventKind::Note(midi_note))?;
        }
        MmlCommand::Rest { duration_ticks } => {
            walk.event(u64::from(duration_ticks), EventKind::Rest)?;
        }
        MmlCommand::SustainedNote {
            midi_note,
            duration_ticks,
        } => {
            check_pitch(midi_note)?;
            let Some(ticks) = duration_ticks else {
                return Err(INFINITE_REASON.to_owned());
            };
            let ticks = u64::try_from(ticks)
                .ok()
                .filter(|ticks| *ticks <= u64::from(u32::MAX))
                .ok_or_else(|| "note duration is not representable exactly".to_owned())?;
            walk.event(ticks, EventKind::Note(midi_note))?;
        }
        MmlCommand::Sequence { .. } | MmlCommand::RepeatStart | MmlCommand::RepeatEnd { .. } => {
            return Err("unexpanded repeat cannot be converted".to_owned());
        }
    }
    Ok(())
}

fn check_pitch(midi_note: u32) -> Result<(), String> {
    let pitch = u8::try_from(midi_note)
        .ok()
        .filter(|pitch| *pitch <= 132)
        .ok_or_else(|| format!("note pitch {midi_note} is outside 0..=132"))?;
    let _ = pitch;
    Ok(())
}

fn expand_commands(commands: &[MmlCommand], out: &mut Vec<MmlCommand>) -> Result<(), String> {
    let mut index = 0;
    while index < commands.len() {
        match &commands[index] {
            MmlCommand::RepeatStart => {
                let mut depth = 1usize;
                let mut end = index + 1;
                while end < commands.len() {
                    match &commands[end] {
                        MmlCommand::RepeatStart => depth += 1,
                        MmlCommand::RepeatEnd { .. } => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    end += 1;
                }
                let Some(MmlCommand::RepeatEnd { play_count }) = commands.get(end) else {
                    return Err("repeat section has no matching end".to_owned());
                };
                let body = &commands[index + 1..end];
                if *play_count == 0 {
                    return Err(INFINITE_REASON.to_owned());
                }
                repeat_body(body, *play_count, out)?;
                index = end + 1;
            }
            MmlCommand::RepeatEnd { .. } => {
                return Err("repeat end has no matching start".to_owned());
            }
            MmlCommand::Sequence {
                commands: body,
                play_count,
            } => {
                if *play_count == 0 {
                    return Err(INFINITE_REASON.to_owned());
                }
                repeat_body(body, *play_count, out)?;
                index += 1;
            }
            other => {
                check_cap(out)?;
                out.push(other.clone());
                index += 1;
            }
        }
    }
    Ok(())
}

fn repeat_body(
    body: &[MmlCommand],
    play_count: u32,
    out: &mut Vec<MmlCommand>,
) -> Result<(), String> {
    if body.is_empty() {
        return Ok(());
    }
    if !contains_event(body) {
        // Zero-duration state repeats are idempotent at one tick: their final
        // state (and side-effect definitions) are reached by one pass, so a
        // huge count stays exactly representable without expanding it.
        return expand_commands(body, out);
    }
    if play_count as usize > MAX_EXPANDED_COMMANDS {
        return Err("repeat expands beyond the representable grid".to_owned());
    }
    for _ in 0..play_count {
        expand_commands(body, out)?;
    }
    Ok(())
}

fn contains_event(commands: &[MmlCommand]) -> bool {
    commands.iter().any(|command| match command {
        MmlCommand::Note { .. } | MmlCommand::Rest { .. } | MmlCommand::SustainedNote { .. } => {
            true
        }
        MmlCommand::Sequence { commands, .. } => contains_event(commands),
        _ => false,
    })
}

fn check_cap(out: &[MmlCommand]) -> Result<(), String> {
    if out.len() >= MAX_EXPANDED_COMMANDS {
        return Err("repeat expands beyond the representable grid".to_owned());
    }
    Ok(())
}
