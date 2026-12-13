//! Play-range slicing for compiled channels, ported from the source `range_sound`.
//!
//! Compiled `tone`, `volume` and `effect` fields may be shortened to one character, so a
//! character slice repeats them by modulo when the requested span runs past the field.
//! `notes` is a token stream and is sliced by token count, never by character count.

/// Iterate the note tokens of a compiled `notes` string: `r` or `<name><octave>`.
pub(super) fn note_tokens(notes: &str) -> NoteTokens<'_> {
    NoteTokens {
        bytes: notes.as_bytes(),
        position: 0,
    }
}

/// Iterator over the note tokens in a compiled `notes` string.
pub(super) struct NoteTokens<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Iterator for NoteTokens<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.bytes.get(self.position..)?;
        let first = *rest.first()?;
        let mut length = 1;
        if first != b'r' {
            if let Some(accidental) = rest.get(1)
                && matches!(accidental, b'#' | b'-')
            {
                length += 1;
            }
            if rest.get(length).is_some_and(u8::is_ascii_digit) {
                length += 1;
            }
        }
        let start = self.position;
        self.position += length;
        Some(std::str::from_utf8(&self.bytes[start..self.position]).unwrap_or(""))
    }
}

/// Slice a one-character-per-tick field the way the source `range_sound` does.
pub(super) fn slice_chars(value: &str, head: usize, length: usize) -> String {
    if value.is_empty() || length == 0 {
        return String::new();
    }
    let count = value.chars().count();
    if count >= head + length {
        return value.chars().skip(head).take(length).collect();
    }
    let characters: Vec<char> = value.chars().collect();
    (0..length)
        .map(|index| characters[(head + index) % count])
        .collect()
}

/// Slice a compiled `notes` token stream, repeating tokens by modulo when short.
pub(super) fn slice_note_tokens(notes: &str, head: usize, length: usize) -> String {
    let count = note_tokens(notes).count();
    if count == 0 || length == 0 {
        return String::new();
    }
    let mut sliced = String::with_capacity(notes.len() * length / count + length);
    if count >= head + length {
        for token in note_tokens(notes).skip(head).take(length) {
            sliced.push_str(token);
        }
        return sliced;
    }
    let tokens: Vec<&str> = note_tokens(notes).collect();
    for index in 0..length {
        sliced.push_str(tokens[(head + index) % count]);
    }
    sliced
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_tokens_keep_accidentals_and_octaves_together() {
        let tokens: Vec<&str> = note_tokens("c3d#4rrf-1").collect();
        assert_eq!(tokens, vec!["c3", "d#4", "r", "r", "f-1"]);
    }

    #[test]
    fn notes_are_sliced_by_token_with_modulo_repeat() {
        assert_eq!(slice_note_tokens("c3d#4rr", 1, 2), "d#4r");
        assert_eq!(slice_note_tokens("c3d#4rr", 1, 5), "d#4rrc3d#4");
        assert_eq!(slice_note_tokens("c3", 0, 3), "c3c3c3");
        assert_eq!(slice_note_tokens("", 0, 3), "");
    }

    #[test]
    fn characters_are_sliced_with_modulo_repeat_for_shortened_fields() {
        assert_eq!(slice_chars("n", 10, 4), "nnnn");
        assert_eq!(slice_chars("012345", 2, 2), "23");
        assert_eq!(slice_chars("01", 1, 4), "1010");
        assert_eq!(slice_chars("", 0, 4), "");
    }
}
