//! Repeat-boundary tie normalization matching pinned `pyxel-core`.
//!
//! Used when the source contains both `&` and `[`: ties shared across repeat
//! boundaries are normalized into shared phrase sequences while preserving
//! Pyxel's gate rules.

use super::command::MmlCommand;

#[derive(Clone)]
struct TieNote {
    midi_note: u32,
    ticks: Option<u128>,
    quantize: u32,
    force_gate: bool,
    connected: bool,
}

#[derive(Clone)]
enum TieItem {
    Command(MmlCommand),
    Note(TieNote),
    Repeat(TiePhrase, u32),
}

#[derive(Clone, Default)]
struct TiePhrase {
    items: Vec<TieItem>,
    has_event: bool,
    terminal: bool,
}

impl TiePhrase {
    fn new(items: Vec<TieItem>) -> Self {
        let has_event = items.iter().any(|item| match item {
            TieItem::Note(_) | TieItem::Command(MmlCommand::Rest { .. }) => true,
            TieItem::Repeat(body, _) => body.has_event,
            TieItem::Command(_) => false,
        });
        let terminal = items.last().is_some_and(|item| match item {
            TieItem::Note(note) => note.ticks.is_none(),
            TieItem::Repeat(body, count) => *count == 0 || body.terminal,
            TieItem::Command(_) => false,
        });
        Self {
            items,
            has_event,
            terminal,
        }
    }

    fn raw_join(mut self, other: Self) -> Self {
        if !self.terminal {
            self.has_event |= other.has_event;
            if !other.items.is_empty() {
                self.terminal = other.terminal;
            }
            self.items.extend(other.items);
        }
        self
    }

    fn edge(&self, last: bool) -> Option<&TieItem> {
        for offset in 0..self.items.len() {
            let index = if last {
                self.items.len() - 1 - offset
            } else {
                offset
            };
            match &self.items[index] {
                item @ (TieItem::Note(_) | TieItem::Command(MmlCommand::Rest { .. })) => {
                    return Some(item);
                }
                TieItem::Repeat(body, _) if body.has_event => return body.edge(last),
                _ => {}
            }
        }
        None
    }

    fn raw_repeat(body: TiePhrase, count: u32) -> Self {
        Self::new(vec![TieItem::Repeat(body, count)])
    }

    fn split_first(mut self) -> (Self, TieItem, Self) {
        let index = self
            .items
            .iter()
            .position(|item| match item {
                TieItem::Note(_) | TieItem::Command(MmlCommand::Rest { .. }) => true,
                TieItem::Repeat(body, _) => body.has_event,
                TieItem::Command(_) => false,
            })
            .expect("phrase contains an event");
        let tail = self.items.split_off(index + 1);
        let event = self.items.pop().unwrap();
        let prefix = Self::new(self.items);
        match event {
            TieItem::Repeat(body, count) => {
                let (before, event, after) = body.clone().split_first();
                let remaining = if count == 1 {
                    Self::default()
                } else {
                    Self::raw_repeat(body, if count == 0 { 0 } else { count - 1 })
                };
                (
                    prefix.raw_join(before),
                    event,
                    after.raw_join(remaining).raw_join(Self::new(tail)),
                )
            }
            _ => (prefix, event, Self::new(tail)),
        }
    }

    fn split_last(mut self) -> (Self, TieItem, Self) {
        let index = self
            .items
            .iter()
            .rposition(|item| match item {
                TieItem::Note(_) | TieItem::Command(MmlCommand::Rest { .. }) => true,
                TieItem::Repeat(body, _) => body.has_event,
                TieItem::Command(_) => false,
            })
            .expect("phrase contains an event");
        let suffix = Self::new(self.items.split_off(index + 1));
        let event = self.items.pop().unwrap();
        let prefix = Self::new(self.items);
        match event {
            TieItem::Repeat(body, count) => {
                debug_assert!(count > 0);
                let (before, event, after) = body.clone().split_last();
                let preceding = if count == 1 {
                    Self::default()
                } else {
                    Self::raw_repeat(body, count - 1)
                };
                (
                    prefix.raw_join(preceding).raw_join(before),
                    event,
                    after.raw_join(suffix),
                )
            }
            _ => (prefix, event, suffix),
        }
    }

    fn join(self, other: Self) -> Result<Self, String> {
        if self.terminal {
            return Ok(self);
        }
        let Some(TieItem::Note(previous)) = self.edge(true) else {
            return Ok(self.raw_join(other));
        };
        if !previous.connected || !other.has_event {
            return Ok(self.raw_join(other));
        }
        let Some(TieItem::Note(next)) = other.edge(false) else {
            return Err("Tie '&' is not followed by a note".to_string());
        };
        if previous.midi_note != next.midi_note {
            return Ok(self.raw_join(other));
        }
        let (before, TieItem::Note(previous), controls) = self.split_last() else {
            unreachable!()
        };
        let (prefix, TieItem::Note(next), after) = other.split_first() else {
            unreachable!()
        };
        let note = TieNote {
            midi_note: previous.midi_note,
            ticks: previous
                .ticks
                .and_then(|a| next.ticks.and_then(|b| a.checked_add(b))),
            quantize: next.quantize,
            force_gate: previous.force_gate || (!next.connected && next.quantize != 100),
            connected: next.connected,
        };
        Ok(before
            .raw_join(Self::new(vec![TieItem::Note(note)]))
            .raw_join(controls)
            .raw_join(prefix)
            .raw_join(after))
    }

    fn repeated(self, count: u32) -> Result<Self, String> {
        if count == 1 || self.terminal {
            return Ok(self);
        }
        let Some(TieItem::Note(tail)) = self.edge(true) else {
            return Ok(Self::raw_repeat(self, count));
        };
        if !tail.connected {
            return Ok(Self::raw_repeat(self, count));
        }
        let Some(TieItem::Note(head)) = self.edge(false) else {
            return Err("Tie '&' is not followed by a note".to_string());
        };
        if tail.midi_note != head.midi_note {
            return Ok(Self::raw_repeat(self, count));
        }
        let (prefix, TieItem::Note(head), remainder) = self.split_first() else {
            unreachable!()
        };
        if !remainder.has_event {
            let note = TieNote {
                ticks: if count == 0 {
                    None
                } else {
                    head.ticks
                        .and_then(|ticks| ticks.checked_mul(u128::from(count)))
                },
                quantize: if count == 0 { 100 } else { head.quantize },
                force_gate: count == 0 || head.force_gate,
                connected: count != 0 && head.connected,
                ..head
            };
            if count == 0 {
                return Ok(prefix.raw_join(Self::new(vec![TieItem::Note(note)])));
            }
            let controls = prefix.clone().raw_join(remainder.clone());
            return Ok(prefix
                .raw_join(Self::new(vec![TieItem::Note(note)]))
                .raw_join(remainder)
                .raw_join(Self::raw_repeat(controls, count - 1)));
        }
        let (middle, TieItem::Note(tail), suffix) = remainder.split_last() else {
            unreachable!()
        };
        let middle = Self::raw_repeat(middle, 1);
        let merged = TieNote {
            force_gate: tail.force_gate || (!head.connected && head.quantize != 100),
            ticks: tail
                .ticks
                .and_then(|a| head.ticks.and_then(|b| a.checked_add(b))),
            ..head.clone()
        };
        let center = Self::new(vec![TieItem::Note(merged)])
            .raw_join(suffix.clone())
            .raw_join(prefix.clone())
            .raw_join(middle.clone());
        let result = prefix
            .raw_join(Self::new(vec![TieItem::Note(head)]))
            .raw_join(middle)
            .raw_join(Self::raw_repeat(
                center,
                if count == 0 { 0 } else { count - 1 },
            ));
        Ok(if count == 0 {
            result
        } else {
            result
                .raw_join(Self::new(vec![TieItem::Note(tail)]))
                .raw_join(suffix)
        })
    }
}

fn compile_tie_phrase(
    phrase: &TiePhrase,
    cache: &mut Vec<(usize, Vec<MmlCommand>)>,
) -> Vec<MmlCommand> {
    let mut commands = Vec::new();
    for item in &phrase.items {
        match item {
            TieItem::Command(command) => commands.push(command.clone()),
            TieItem::Note(note) => {
                if note.force_gate {
                    commands.push(MmlCommand::Quantize {
                        gate_percent: if note.connected { 100 } else { note.quantize },
                    });
                }
                match note.ticks.and_then(|ticks| u32::try_from(ticks).ok()) {
                    Some(duration_ticks) => commands.push(MmlCommand::Note {
                        midi_note: note.midi_note,
                        duration_ticks,
                    }),
                    None => commands.push(MmlCommand::SustainedNote {
                        midi_note: note.midi_note,
                        duration_ticks: note.ticks,
                    }),
                }
            }
            TieItem::Repeat(body, play_count) => {
                let identity = body as *const TiePhrase as usize;
                let body_commands =
                    if let Some((_, cached)) = cache.iter().find(|(key, _)| *key == identity) {
                        cached.clone()
                    } else {
                        let compiled = compile_tie_phrase(body, cache);
                        cache.push((identity, compiled.clone()));
                        compiled
                    };
                commands.push(MmlCommand::Sequence {
                    commands: body_commands,
                    play_count: *play_count,
                });
            }
        }
    }
    commands
}

pub(super) fn normalize_repeat_ties(
    commands: Vec<MmlCommand>,
    connections: Vec<(usize, u32, bool)>,
) -> Result<Vec<MmlCommand>, String> {
    let mut connections = connections.into_iter();
    let mut next_connection = connections.next();
    let mut phrases = vec![TiePhrase::default()];
    for (index, command) in commands.into_iter().enumerate() {
        let phrase = match command {
            MmlCommand::RepeatStart => {
                phrases.push(TiePhrase::default());
                continue;
            }
            MmlCommand::RepeatEnd { play_count } => phrases.pop().unwrap().repeated(play_count)?,
            MmlCommand::Note {
                midi_note,
                duration_ticks,
            } => {
                let (note_index, quantize, connected) =
                    next_connection.take().expect("note metadata");
                debug_assert_eq!(index, note_index);
                next_connection = connections.next();
                TiePhrase::new(vec![TieItem::Note(TieNote {
                    midi_note,
                    ticks: Some(u128::from(duration_ticks)),
                    quantize,
                    force_gate: connected || quantize != 100,
                    connected,
                })])
            }
            command => TiePhrase::new(vec![TieItem::Command(command)]),
        };
        let previous = std::mem::take(phrases.last_mut().unwrap());
        *phrases.last_mut().unwrap() = previous.join(phrase)?;
    }
    Ok(compile_tie_phrase(&phrases.pop().unwrap(), &mut Vec::new()))
}
