//! Character stream and token readers matching pinned `pyxel-core`.
//!
//! Error positions are byte offsets into the input and every message is
//! formatted `MML:<pos>: <message>`, identical to `Sound::set_mml`.

pub(crate) const RANGE_ALL: (i32, i32) = (i32::MIN, i32::MAX);
pub(crate) const RANGE_GE0: (i32, i32) = (0, i32::MAX);
pub(crate) const RANGE_GE1: (i32, i32) = (1, i32::MAX);
pub(crate) const RANGE_QUANTIZE: (i32, i32) = (0, 100);
pub(crate) const RANGE_VOLUME: (i32, i32) = (0, 127);
pub(crate) const RANGE_OCTAVE: (i32, i32) = (-1, 9);
pub(crate) const RANGE_LENGTH: (i32, i32) = (1, 192);

/// Byte-offset cursor over the MML source.
pub(crate) struct CharStream<'a> {
    bytes: &'a [u8],
    pub(crate) pos: usize,
}

impl<'a> CharStream<'a> {
    pub(crate) fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.bytes.get(self.pos).map(|&byte| byte as char)
    }

    pub(crate) fn advance(&mut self) -> Option<char> {
        let value = self.bytes.get(self.pos).map(|&byte| byte as char);
        if value.is_some() {
            self.pos += 1;
        }
        value
    }

    pub(crate) fn error(&self, message: &str) -> String {
        format!("MML:{}: {}", self.pos, message)
    }

    pub(crate) fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(self.error(message))
    }
}

pub(crate) fn skip_whitespace(stream: &mut CharStream) {
    while stream.peek().is_some_and(char::is_whitespace) {
        stream.advance();
    }
}

pub(crate) enum ParseNumberError {
    Missing(String),
    Invalid(String),
}

pub(crate) fn parse_number<T: TryFrom<i32>>(
    stream: &mut CharStream,
    name: &str,
    range: (i32, i32),
) -> Result<T, ParseNumberError> {
    skip_whitespace(stream);
    let pos = stream.pos;
    let negative = stream.peek() == Some('-');
    if negative {
        stream.advance();
    }

    let mut value: i32 = 0;
    let mut has_digit = false;
    while let Some(character) = stream.peek() {
        if let Some(digit) = character.to_digit(10) {
            value = value.saturating_mul(10).saturating_add(digit as i32);
            has_digit = true;
            stream.advance();
        } else {
            break;
        }
    }
    if !has_digit {
        let err_char = stream.peek().map_or(String::new(), |c| c.to_string());
        stream.pos = pos;
        return Err(ParseNumberError::Missing(err_char));
    }

    if negative {
        value = -value;
    }
    if value < range.0 {
        return Err(ParseNumberError::Invalid(
            stream.error(&format!("'{name}' is below minimum {}", range.0)),
        ));
    }
    if value > range.1 {
        return Err(ParseNumberError::Invalid(
            stream.error(&format!("'{name}' exceeds maximum {}", range.1)),
        ));
    }

    T::try_from(value).map_err(|_| {
        ParseNumberError::Invalid(stream.error(&format!("Invalid value for '{name}'")))
    })
}

pub(crate) fn expect_number<T: TryFrom<i32>>(
    stream: &mut CharStream,
    name: &str,
    range: (i32, i32),
) -> Result<T, String> {
    match parse_number(stream, name, range) {
        Ok(value) => Ok(value),
        Err(ParseNumberError::Missing(actual)) => {
            stream.fail(&format!("Expected value for '{name}' but found '{actual}'"))
        }
        Err(ParseNumberError::Invalid(error)) => Err(error),
    }
}

pub(crate) fn parse_string(stream: &mut CharStream, literal: &str) -> Result<String, String> {
    skip_whitespace(stream);
    let pos = stream.pos;
    let mut parsed = String::new();

    for expected in literal.chars() {
        match stream.peek() {
            Some(character) if character.eq_ignore_ascii_case(&expected) => {
                if let Some(advanced) = stream.advance() {
                    parsed.push(advanced);
                }
            }
            Some(character) => {
                parsed.push(character);
                stream.pos = pos;
                return Err(parsed);
            }
            None => {
                stream.pos = pos;
                return Err(parsed);
            }
        }
    }
    Ok(parsed)
}

pub(crate) fn expect_string(stream: &mut CharStream, literal: &str) -> Result<(), String> {
    if let Err(actual) = parse_string(stream, literal) {
        return stream.fail(&format!("Expected '{literal}' but found '{actual}'"));
    }
    Ok(())
}

pub(crate) fn parse_command<T: TryFrom<i32>>(
    stream: &mut CharStream,
    name: &str,
    range: (i32, i32),
) -> Result<Option<T>, String> {
    if parse_string(stream, name).is_ok() {
        return Ok(Some(expect_number(stream, name, range)?));
    }
    Ok(None)
}
