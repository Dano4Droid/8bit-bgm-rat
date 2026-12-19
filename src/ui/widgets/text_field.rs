//! A single-line text field: printable characters append at the cursor; Backspace,
//! Delete, Left, Right, Home and End edit; Enter commits and Esc cancels.
//!
//! The field owns no rendering state. A name field used by the library pages is the
//! same widget with [`TextField::name`], which restricts the accepted characters.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// The character cap for name fields.
pub const NAME_MAX_CHARS: usize = 64;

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

/// Which characters a field accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Free,
    Name,
    Pattern,
}

/// An editable single-line value with a char-indexed cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextField {
    value: Vec<char>,
    cursor: usize,
    max_chars: usize,
    charset: Charset,
}

impl TextField {
    /// A field preloaded with `value`.
    pub fn new(value: &str) -> Self {
        Self::with_limit(value, usize::MAX, Charset::Free)
    }

    /// A name field: ASCII letters in both cases, `0-9`, space, `-` and `_`, and at
    /// most [`NAME_MAX_CHARS`] characters.
    pub fn name(value: &str) -> Self {
        Self::with_limit(value, NAME_MAX_CHARS, Charset::Name)
    }

    /// A pattern-name field: printable ASCII (`0x20..=0x7E`), and at most
    /// [`NAME_MAX_CHARS`] characters.
    pub fn pattern_name(value: &str) -> Self {
        Self::with_limit(value, NAME_MAX_CHARS, Charset::Pattern)
    }

    fn with_limit(value: &str, max_chars: usize, charset: Charset) -> Self {
        // Load the whole value: the limit governs typing, and the built-in library
        // already carries names longer than it.
        let value: Vec<char> = value.chars().collect();
        let cursor = value.len();
        Self {
            value,
            cursor,
            max_chars,
            charset,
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
        match self.charset {
            Charset::Free => true,
            Charset::Name => c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'),
            Charset::Pattern => c.is_ascii_graphic() || c == ' ',
        }
    }

    /// Insert pasted text at the cursor with the same charset filtering and
    /// length cap as key typing; rejected characters are dropped.
    pub fn insert_str(&mut self, text: &str) -> TextFieldOutcome {
        let mut edited = false;
        for c in text.chars() {
            if c.is_control() || !self.accepts(c) || self.value.len() >= self.max_chars {
                continue;
            }
            self.value.insert(self.cursor, c);
            self.cursor += 1;
            edited = true;
        }
        if edited {
            TextFieldOutcome::Edited
        } else {
            TextFieldOutcome::Ignored
        }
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
    fn a_pattern_name_field_takes_printable_ascii_only() {
        let mut field = TextField::pattern_name("");
        for c in " *!#~_-.AZaz09".chars() {
            field.handle_key(key(KeyCode::Char(c)));
        }
        assert_eq!(field.value(), " *!#~_-.AZaz09");

        let mut field = TextField::pattern_name("");
        for c in ['é', '★', '\x01', '\x7f'] {
            assert_eq!(
                field.handle_key(key(KeyCode::Char(c))),
                TextFieldOutcome::Ignored
            );
        }
        assert_eq!(field.value(), "");
    }

    #[test]
    fn a_pattern_name_field_caps_typing_at_sixty_four_chars() {
        let mut field = TextField::pattern_name("");
        for _ in 0..70 {
            field.handle_key(key(KeyCode::Char('a')));
        }
        assert_eq!(field.value().chars().count(), NAME_MAX_CHARS);
    }

    #[test]
    fn a_pattern_name_field_keeps_a_longer_loaded_value_whole() {
        let mut field = TextField::pattern_name(&"x".repeat(70));
        assert_eq!(field.value().chars().count(), 70);
        field.handle_key(key(KeyCode::Char('y')));
        assert_eq!(field.value().chars().count(), 70);
        for _ in 0..7 {
            field.handle_key(key(KeyCode::Backspace));
        }
        assert_eq!(field.value().chars().count(), 63);
        field.handle_key(key(KeyCode::Char('y')));
        assert_eq!(field.value().chars().count(), 64);
        assert!(field.value().ends_with('y'));
    }

    #[test]
    fn a_name_field_takes_the_name_charset_and_sixty_four_chars() {
        let mut field = TextField::name("");
        for c in "Ab9 -_!.#".chars() {
            field.handle_key(key(KeyCode::Char(c)));
        }
        assert_eq!(field.value(), "Ab9 -_");

        let mut field = TextField::name("");
        for _ in 0..70 {
            field.handle_key(key(KeyCode::Char('a')));
        }
        assert_eq!(field.value().chars().count(), NAME_MAX_CHARS);
    }

    #[test]
    fn insert_str_inserts_at_the_cursor_and_filters_by_charset_and_cap() {
        let mut field = TextField::name("old");
        field.cursor = 1;
        assert_eq!(field.insert_str("!N\new"), TextFieldOutcome::Edited);
        assert_eq!(field.value(), "oNewld");
        assert_eq!(field.cursor(), 4);

        let mut field = TextField::name("");
        assert_eq!(field.insert_str("!.#"), TextFieldOutcome::Ignored);
        assert_eq!(field.value(), "");

        let mut field = TextField::name("");
        field.insert_str(&"a".repeat(80));
        assert_eq!(field.value().chars().count(), NAME_MAX_CHARS);
        assert_eq!(field.insert_str("b"), TextFieldOutcome::Ignored);
    }

    #[test]
    fn insert_str_drops_controls_and_respects_the_pattern_charset() {
        let mut field = TextField::new("ab");
        field.insert_str("\n\r\t!");
        assert_eq!(field.value(), "ab!");

        let mut field = TextField::pattern_name("ab");
        field.insert_str(" \n*é~");
        assert_eq!(field.value(), "ab *~");
    }
}
