//! A single-line text field: printable characters append at the cursor; Backspace,
//! Delete, Left, Right, Home and End edit; Enter commits and Esc cancels.
//!
//! The field owns no rendering state. A name field used by the library pages is the
//! same widget with [`TextField::name`], which restricts the accepted characters.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key did to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldOutcome {
    /// The key was handled and only the value/cursor moved.
    Edited,
    /// The value is ready; the caller closes the field.
    Commit,
    /// The caller keeps the previous value.
    Cancel,
    /// The key is not a field key.
    Ignored,
}

/// An editable single-line value with a char-indexed cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextField {
    value: Vec<char>,
    cursor: usize,
    max_chars: usize,
    name_charset: bool,
}

impl TextField {
    /// A field preloaded with `value`.
    pub fn new(value: &str) -> Self {
        Self::with_limit(value, usize::MAX, false)
    }

    /// A name field: `a-z`, `0-9`, space, `-` and `_`, at most 15 characters.
    pub fn name(value: &str) -> Self {
        Self::with_limit(value, 15, true)
    }

    fn with_limit(value: &str, max_chars: usize, name_charset: bool) -> Self {
        // Load the whole value: the limit governs typing, and the built-in library
        // already carries names longer than it.
        let value: Vec<char> = value.chars().collect();
        let cursor = value.len();
        Self {
            value,
            cursor,
            max_chars,
            name_charset,
        }
    }

    /// The current text.
    pub fn value(&self) -> String {
        self.value.iter().collect()
    }

    /// The trimmed text, which is what file actions use.
    pub fn trimmed(&self) -> String {
        self.value().trim().to_owned()
    }

    /// The cursor position in chars.
    #[allow(dead_code)]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Whether `c` may be appended.
    pub fn accepts(&self, c: char) -> bool {
        !self.name_charset
            || (c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ' ' | '-' | '_'))
    }

    /// Apply one key.
    pub fn handle_key(&mut self, key: KeyEvent) -> TextFieldOutcome {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            return TextFieldOutcome::Ignored;
        }
        match key.code {
            KeyCode::Enter => TextFieldOutcome::Commit,
            KeyCode::Esc => TextFieldOutcome::Cancel,
            KeyCode::Char(c) if self.accepts(c) => {
                if self.value.len() < self.max_chars {
                    self.value.insert(self.cursor, c);
                    self.cursor += 1;
                    TextFieldOutcome::Edited
                } else {
                    TextFieldOutcome::Edited
                }
            }
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.value.remove(self.cursor);
                }
                TextFieldOutcome::Edited
            }
            KeyCode::Delete => {
                if self.cursor < self.value.len() {
                    self.value.remove(self.cursor);
                }
                TextFieldOutcome::Edited
            }
            KeyCode::Left => {
                self.cursor = self.cursor.saturating_sub(1);
                TextFieldOutcome::Edited
            }
            KeyCode::Right => {
                if self.cursor < self.value.len() {
                    self.cursor += 1;
                }
                TextFieldOutcome::Edited
            }
            KeyCode::Home => {
                self.cursor = 0;
                TextFieldOutcome::Edited
            }
            KeyCode::End => {
                self.cursor = self.value.len();
                TextFieldOutcome::Edited
            }
            _ => TextFieldOutcome::Ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn editing_keys_follow_the_shared_editor_contract() {
        let mut field = TextField::new("abcd");
        field.cursor = 0;
        assert_eq!(
            field.handle_key(key(KeyCode::Right)),
            TextFieldOutcome::Edited
        );
        field.handle_key(key(KeyCode::Char('X')));
        assert_eq!(field.value(), "aXbcd");
        field.handle_key(key(KeyCode::Delete));
        assert_eq!(field.value(), "aXcd");
        field.handle_key(key(KeyCode::Backspace));
        assert_eq!(field.value(), "acd");
        field.handle_key(key(KeyCode::Home));
        assert_eq!(field.cursor(), 0);
        field.handle_key(key(KeyCode::Char('Z')));
        assert_eq!(field.value(), "Zacd");
        field.handle_key(key(KeyCode::End));
        assert_eq!(field.cursor(), 4);
        assert_eq!(
            field.handle_key(key(KeyCode::Enter)),
            TextFieldOutcome::Commit
        );
        assert_eq!(
            field.handle_key(key(KeyCode::Esc)),
            TextFieldOutcome::Cancel
        );
    }

    #[test]
    fn a_name_field_keeps_a_longer_loaded_value_whole() {
        let name = "VIm - VIIb - VIb - V - VIm - VIIb - VIb - V";
        let field = TextField::name(name);
        assert_eq!(field.value(), name);
    }

    #[test]
    fn a_name_field_takes_only_the_name_charset_and_fifteen_chars() {
        let mut field = TextField::name("Kit");
        for c in " abcd_efghijklmnopqrstuvwxyz!".chars() {
            field.handle_key(key(KeyCode::Char(c)));
        }
        assert_eq!(field.value(), "Kit abcd_efghij");
        assert_eq!(field.value().chars().count(), 15);
    }
}
