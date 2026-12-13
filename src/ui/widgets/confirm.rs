//! A centered confirmation dialog rendered inside the content area.
//!
//! The initial focus is the last option, so a stray Enter never destroys anything;
//! `←`/`→` and `Tab` move, `Enter` confirms and `Esc` cancels.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

/// What a confirm key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    /// The selected option index was confirmed.
    Confirmed(usize),
    /// The user cancelled.
    Cancelled,
    /// Selection moved.
    Moved,
}

/// A prompt plus a row of options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub prompt: String,
    pub options: Vec<String>,
    pub selected: usize,
}

impl Confirm {
    /// A prompt whose initial focus is the last (non-destructive) option.
    pub fn new(prompt: impl Into<String>, options: &[&str]) -> Self {
        Self {
            prompt: prompt.into(),
            options: options.iter().map(|option| (*option).to_owned()).collect(),
            selected: options.len().saturating_sub(1),
        }
    }

    /// Handle one key.
    pub fn handle_key(&mut self, key: &KeyEvent) -> ConfirmOutcome {
        let exhausted = self.options.is_empty();
        match key.code {
            KeyCode::Enter if !exhausted => return ConfirmOutcome::Confirmed(self.selected),
            KeyCode::Esc => return ConfirmOutcome::Cancelled,
            KeyCode::Left => {
                if !exhausted {
                    self.selected = self.selected.saturating_sub(1);
                }
            }
            KeyCode::Right => {
                if !exhausted {
                    self.selected = (self.selected + 1).min(self.options.len() - 1);
                }
            }
            KeyCode::Tab if !exhausted => {
                self.selected = if key.modifiers.contains(KeyModifiers::SHIFT) {
                    self.selected.saturating_sub(1)
                } else {
                    (self.selected + 1) % self.options.len()
                };
            }
            KeyCode::BackTab if !exhausted => {
                self.selected = self.selected.saturating_sub(1);
            }
            _ => return ConfirmOutcome::Moved,
        }
        ConfirmOutcome::Moved
    }

    /// Render the dialog centered inside `area`.
    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let width = (self.prompt.chars().count() as u16)
            .max(
                self.options
                    .iter()
                    .map(|option| option.len() as u16 + 4)
                    .sum(),
            )
            .saturating_add(4)
            .min(area.width);
        let height = 3u16.min(area.height);
        let dialog = centered(area, width.max(12), height);
        frame.render_widget(Clear, dialog);
        let mut spans = Vec::new();
        for (index, option) in self.options.iter().enumerate() {
            let style = if index == self.selected {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            spans.push(Span::styled(format!(" {option} "), style));
        }
        let lines = vec![
            Line::from(self.prompt.clone()),
            Line::from(spans),
            Line::from(Span::styled(
                "Enter confirm  Esc cancel",
                Style::default().add_modifier(Modifier::DIM),
            )),
        ];
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title("Confirm")),
            dialog,
        );
    }
}

/// A rectangle of `width` x `height` centered in `area`.
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let horizontal = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .split(area)[0];
    Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .split(horizontal)[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn initial_focus_is_the_non_destructive_option_and_moves() {
        let mut confirm = Confirm::new("Save changes?", &["Save", "Discard", "Cancel"]);
        assert_eq!(confirm.selected, 2);
        assert_eq!(
            confirm.handle_key(&key(KeyCode::Left)),
            ConfirmOutcome::Moved
        );
        assert_eq!(confirm.selected, 1);
        confirm.handle_key(&key(KeyCode::Tab));
        assert_eq!(confirm.selected, 2);
        confirm.handle_key(&key(KeyCode::Tab));
        assert_eq!(confirm.selected, 0);
        assert_eq!(
            confirm.handle_key(&key(KeyCode::Esc)),
            ConfirmOutcome::Cancelled
        );
        assert_eq!(
            confirm.handle_key(&key(KeyCode::Enter)),
            ConfirmOutcome::Confirmed(0)
        );
    }
}
