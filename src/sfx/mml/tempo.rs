//! Effective start tempo rules, shared-tempo agreement and tempo
//! normalization for Pyxel MML voices.

use super::command::{DEFAULT_TEMPO, MmlCommand};
use super::parse::parse_mml;
use super::spans::{TempoSpan, remove_spans, tempo_spans};

/// Shared start tempo agreement across a document's content voices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedTempo {
    /// Every content voice agrees on this start BPM (default 120 when no
    /// voice has content).
    Agreed(u32),
    /// Content voices disagree on their effective start tempo.
    Mixed,
    /// At least one voice is invalid MML.
    Invalid,
}

impl SharedTempo {
    /// User-facing label: the number, `mixed` or `-`.
    pub fn label(self) -> String {
        match self {
            Self::Agreed(bpm) => bpm.to_string(),
            Self::Mixed => "mixed".to_owned(),
            Self::Invalid => "-".to_owned(),
        }
    }
}

/// Shared start tempo across all content voices; empty/whitespace voices are
/// ignored and never cause `Mixed`.
pub(crate) fn shared_tempo_state(voices: &[String]) -> SharedTempo {
    let mut agreed: Option<u32> = None;
    let mut content = false;
    for text in voices {
        if text.trim().is_empty() {
            continue;
        }
        let Ok(commands) = parse_mml(text) else {
            return SharedTempo::Invalid;
        };
        content = true;
        let tempo = effective_start_tempo(&commands);
        match agreed {
            None => agreed = Some(tempo),
            Some(existing) if existing != tempo => return SharedTempo::Mixed,
            Some(_) => {}
        }
    }
    let _ = content;
    SharedTempo::Agreed(agreed.unwrap_or(DEFAULT_TEMPO))
}

/// Effective start tempo for one voice's parsed commands: the last `T`
/// before the first Note/Rest event, or the last `T` anywhere in an
/// eventless voice, default 120.
pub(crate) fn effective_start_tempo(commands: &[MmlCommand]) -> u32 {
    let mut walk = TempoWalk {
        seen_event: false,
        leading: None,
        last: None,
    };
    visit(commands, &mut walk);
    if walk.seen_event {
        walk.leading.unwrap_or(DEFAULT_TEMPO)
    } else {
        walk.last.unwrap_or(DEFAULT_TEMPO)
    }
}

struct TempoWalk {
    seen_event: bool,
    leading: Option<u32>,
    last: Option<u32>,
}

fn visit(commands: &[MmlCommand], walk: &mut TempoWalk) {
    for command in commands {
        match command {
            MmlCommand::Tempo { bpm, .. } => {
                walk.last = Some(*bpm);
                if !walk.seen_event {
                    walk.leading = Some(*bpm);
                }
            }
            MmlCommand::Note { .. }
            | MmlCommand::Rest { .. }
            | MmlCommand::SustainedNote { .. } => walk.seen_event = true,
            MmlCommand::Sequence { commands, .. } => visit(commands, walk),
            _ => {}
        }
    }
}

/// Normalize one content voice to exactly one leading `T<bpm>`: remove every
/// `T` before its first event (all `T` in an eventless voice) and prepend
/// `T<bpm>`; post-event commands and all other text stay untouched.
pub(crate) fn normalize_voice_tempo(text: &str, bpm: u32) -> Result<String, String> {
    let spans = tempo_spans(text)?;
    let leading: Vec<TempoSpan> = spans
        .into_iter()
        .filter(|span| span.before_first_event)
        .collect();
    let remainder = remove_spans(text, &leading);
    if remainder.is_empty() {
        Ok(format!("T{bpm}"))
    } else {
        Ok(format!("T{bpm} {remainder}"))
    }
}
