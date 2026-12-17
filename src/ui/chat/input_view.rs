//! Visual layout for the Chat prompt draft: soft wrapping only.
//!
//! The draft itself stays a single-line, char-indexed
//! [`crate::ui::widgets::TextField`]; this module decides which visual
//! rows it occupies and where its cursor lands, without touching
//! editing or sending. Rows are built from the text in order: spaces
//! (leading, repeated, or a draft of nothing but spaces) are preserved
//! as content, a word that fits a fresh row moves there whole, and a
//! word longer than any row is hard-split. The one exception is a space
//! run that straddles a full line after a word: the spaces that fit
//! trail the previous row and the overflow is the line break itself,
//! so the cursor after those spaces sits at the next row's start.

use ratatui::text::Span;

/// Visual rows shown at most; continuation rows indent by the prefix width.
const MAX_ROWS: usize = 3;
const PREFIX: &str = "> ";
const INDENT: &str = "  ";

/// Prefixed visible lines (at most [`MAX_ROWS`]), the pre-window row
/// count, and the cursor's window row / column offset from the left edge.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InputView {
    pub(crate) lines: Vec<String>,
    pub(crate) total_rows: usize,
    pub(crate) cursor_row: usize,
    pub(crate) cursor_offset: usize,
}

/// Lay out `text` for an input area `area_width` columns wide, with the
/// cursor `cursor_chars` characters into the text.
pub(crate) fn layout(text: &str, cursor_chars: usize, area_width: usize) -> InputView {
    let text_width = area_width.saturating_sub(PREFIX.len()).max(1);
    let rows = wrap_rows(text, text_width);
    let (cursor_row, cursor_col) = locate(&rows, text.chars().count(), cursor_chars);

    // Follow the cursor with the smallest scroll: the window only
    // moves once the cursor passes its last row.
    let total_rows = rows.len();
    let start = if total_rows <= MAX_ROWS {
        0
    } else {
        cursor_row
            .saturating_sub(MAX_ROWS - 1)
            .min(total_rows - MAX_ROWS)
    };
    let end = (start + MAX_ROWS).min(total_rows);
    let lines = rows[start..end]
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let head = if start + index == 0 { PREFIX } else { INDENT };
            format!("{head}{}", row.text)
        })
        .collect();

    InputView {
        lines,
        total_rows,
        cursor_row: cursor_row - start,
        cursor_offset: PREFIX.len() + cursor_col,
    }
}

/// One visual row: the char range of the draft it renders. Consecutive
/// rows can leave a gap of consumed break spaces between them.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    start: usize,
    end: usize,
    text: String,
}

impl Row {
    fn new(start: usize, end: usize, text: String) -> Self {
        Self { start, end, text }
    }
}

/// Map a char-indexed cursor to `(row, display column within the row's
/// text)`. The cursor sits before the character at its index, so a
/// cursor at a hard-split boundary belongs to the next row; a cursor
/// among consumed break spaces also lands at that next row's start.
fn locate(rows: &[Row], total_chars: usize, cursor_chars: usize) -> (usize, usize) {
    let cursor = cursor_chars.min(total_chars);
    if cursor == total_chars {
        let last = rows.len() - 1;
        return (last, display_width(&rows[last].text));
    }
    if let Some(index) = rows
        .iter()
        .position(|row| row.start <= cursor && cursor < row.end)
    {
        let row = &rows[index];
        let before: String = row.text.chars().take(cursor - row.start).collect();
        return (index, display_width(&before));
    }
    let next = rows
        .iter()
        .position(|row| cursor < row.start)
        .unwrap_or(rows.len() - 1);
    (next, 0)
}

/// Word-wrap `text` into rows of at most `text_width` display columns.
fn wrap_rows(text: &str, text_width: usize) -> Vec<Row> {
    let chars: Vec<char> = text.chars().collect();
    let mut builder = Builder::new(&chars, text_width);
    let mut index = 0;
    while index < chars.len() {
        let spaces = chars[index] == ' ';
        let mut end = index + 1;
        while end < chars.len() && (chars[end] == ' ') == spaces {
            end += 1;
        }
        if spaces {
            builder.space_run(index, end);
        } else {
            builder.word_run(index, end);
        }
        index = end;
    }
    builder.finish()
}

/// Accessible widths via ratatui measurement, so the layout follows
/// display columns rather than char counts.
fn display_width(text: &str) -> usize {
    Span::raw(text).width()
}

fn char_width(c: char) -> usize {
    display_width(&c.to_string())
}

/// The end (exclusive) of the longest run from `from` that fits
/// `max_width` columns, always taking at least one char so a character
/// wider than the row still makes progress.
fn take_fit(chars: &[char], from: usize, end: usize, max_width: usize) -> usize {
    let mut index = from;
    let mut width = 0;
    while index < end {
        let char_width = char_width(chars[index]);
        if index > from && width + char_width > max_width {
            break;
        }
        width += char_width;
        index += 1;
    }
    index
}

/// Incremental row builder over the draft's chars.
struct Builder<'a> {
    chars: &'a [char],
    limit: usize,
    rows: Vec<Row>,
    text: String,
    width: usize,
    start: usize,
    end: usize,
    started: bool,
    has_word: bool,
}

impl<'a> Builder<'a> {
    fn new(chars: &'a [char], limit: usize) -> Self {
        Self {
            chars,
            limit,
            rows: Vec::new(),
            text: String::new(),
            width: 0,
            start: 0,
            end: 0,
            started: false,
            has_word: false,
        }
    }

    fn finish(mut self) -> Vec<Row> {
        if self.started {
            self.push_row();
        }
        if self.rows.is_empty() {
            self.rows.push(Row::new(0, 0, String::new()));
        }
        self.rows
    }

    fn push_row(&mut self) {
        if !self.started {
            return;
        }
        self.rows.push(Row::new(
            self.start,
            self.end,
            std::mem::take(&mut self.text),
        ));
        self.started = false;
        self.width = 0;
        self.has_word = false;
    }

    /// Begin an as-yet-empty row at char `index` (a pending row after a
    /// consumed break, kept so a trailing break still shows a row).
    fn start_at(&mut self, index: usize) {
        self.started = true;
        self.start = index;
        self.end = index;
        self.width = 0;
        self.has_word = false;
        self.text.clear();
    }

    fn append(&mut self, start: usize, end: usize, word: bool) {
        if !self.started {
            self.started = true;
            self.start = start;
        }
        self.text.extend(&self.chars[start..end]);
        self.end = end;
        self.width = display_width(&self.text);
        if word {
            self.has_word = true;
        }
    }

    fn space_run(&mut self, start: usize, end: usize) {
        let mut index = start;
        while index < end {
            let room = self.limit.saturating_sub(self.width);
            let remaining = end - index;
            if remaining <= room {
                self.append(index, end, false);
                return;
            }
            if self.has_word {
                // Spaces that fit trail the word; the overflow spaces
                // are consumed as the break (see the module doc).
                if room > 0 {
                    self.append(index, index + room, false);
                }
                self.push_row();
                self.start_at(end);
                return;
            }
            if room == 0 {
                self.push_row();
                continue;
            }
            // Leading or spaces-only content wraps by splitting the run.
            self.append(index, index + room, false);
            self.push_row();
            index += room;
        }
    }

    fn word_run(&mut self, start: usize, end: usize) {
        let word_width = display_width(&self.chars[start..end].iter().collect::<String>());
        let room = self.limit.saturating_sub(self.width);
        if word_width <= room {
            self.append(start, end, true);
        } else if self.has_word && word_width <= self.limit {
            // Fits a fresh row whole: move there instead of splitting.
            self.push_row();
            self.append(start, end, true);
        } else {
            // The row holds only spaces (leading content the word flows
            // after), or the word fits no row whole and fills as it splits.
            self.fill_word(start, end);
        }
    }

    fn fill_word(&mut self, start: usize, end: usize) {
        let mut index = start;
        while index < end {
            if self.started && self.width >= self.limit {
                self.push_row();
                continue;
            }
            let room = if self.started {
                self.limit.saturating_sub(self.width)
            } else {
                self.limit
            };
            if self.started && !self.text.is_empty() && char_width(self.chars[index]) > room {
                self.push_row();
                continue;
            }
            let chunk_end = take_fit(self.chars, index, end, room);
            self.append(index, chunk_end, true);
            index = chunk_end;
            if index < end {
                self.push_row();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(text: &str, cursor: usize, area_width: usize) -> InputView {
        layout(text, cursor, area_width)
    }

    #[test]
    fn short_and_empty_drafts_take_one_row() {
        assert_eq!(
            view("hello", 5, 100),
            InputView {
                lines: vec!["> hello".to_owned()],
                total_rows: 1,
                cursor_row: 0,
                cursor_offset: 7,
            }
        );
        let empty = view("", 0, 100);
        assert_eq!(empty.lines, ["> "]);
        assert_eq!(
            (empty.total_rows, empty.cursor_row, empty.cursor_offset),
            (1, 0, 2)
        );
    }

    #[test]
    fn wraps_to_two_and_three_rows_at_narrow_width() {
        let two = view("hello world", 11, 12);
        assert_eq!(two.lines, ["> hello ", "  world"]);
        assert_eq!(two.total_rows, 2);
        assert_eq!((two.cursor_row, two.cursor_offset), (1, 7));

        let three = view("hello world foobar", 18, 12);
        assert_eq!(three.lines, ["> hello ", "  world ", "  foobar"]);
        assert_eq!(three.total_rows, 3);
        assert_eq!((three.cursor_row, three.cursor_offset), (2, 8));
    }

    #[test]
    fn exact_fill_break_consumes_the_separator_space() {
        let wrapped = view("hello world", 11, 7);
        assert_eq!(wrapped.lines, ["> hello", "  world"]);
        assert_eq!(wrapped.total_rows, 2);
        // A cursor at or after the consumed space is at the next row's
        // start; one before it trails the first word.
        assert_eq!(
            (
                view("hello world", 5, 7).cursor_row,
                view("hello world", 5, 7).cursor_offset
            ),
            (1, 2)
        );
        assert_eq!(
            (
                view("hello world", 4, 7).cursor_row,
                view("hello world", 4, 7).cursor_offset
            ),
            (0, 6)
        );
    }

    #[test]
    fn over_three_rows_the_window_follows_the_cursor() {
        let text = "foobar foobar foobar foobar foobar";
        let end = view(text, text.chars().count(), 12);
        assert_eq!(end.total_rows, 5);
        assert_eq!(end.lines, ["  foobar ", "  foobar ", "  foobar"]);
        assert_eq!((end.cursor_row, end.cursor_offset), (2, 8));

        let home = view(text, 0, 12);
        assert_eq!(home.lines, ["> foobar ", "  foobar ", "  foobar "]);
        assert_eq!((home.cursor_row, home.cursor_offset), (0, 2));

        // Cursor at the fourth row's start: the window slid by one.
        let middle = view(text, 21, 12);
        assert_eq!(middle.lines, ["  foobar ", "  foobar ", "  foobar "]);
        assert_eq!((middle.cursor_row, middle.cursor_offset), (2, 2));
    }

    #[test]
    fn spaces_are_content_not_separators() {
        // Multiple spaces inside a row survive untouched.
        assert_eq!(view("a  b", 4, 100).lines, ["> a  b"]);
        // A spaces-only draft wraps by splitting the run.
        let spaces = view("     ", 5, 6);
        assert_eq!(spaces.lines, [">     ", "   "]);
        assert_eq!(spaces.total_rows, 2);
        assert_eq!((spaces.cursor_row, spaces.cursor_offset), (1, 3));
        // Leading spaces stay on the first row; the word flows after them.
        let leading = view("  hello", 7, 7);
        assert_eq!(leading.lines, [">   hel", "  lo"]);
        assert_eq!((leading.cursor_row, leading.cursor_offset), (1, 4));
    }

    #[test]
    fn long_words_hard_split_and_cursor_maps_before_the_char() {
        let split = view("abcdefghij", 10, 6);
        assert_eq!(split.lines, ["> abcd", "  efgh", "  ij"]);
        assert_eq!(
            (split.total_rows, split.cursor_row, split.cursor_offset),
            (3, 2, 4)
        );
        // A long word after a short one fills the rest of the row first.
        let mixed = view("hi abcdefgh", 11, 7);
        assert_eq!(mixed.lines, ["> hi ab", "  cdefg", "  h"]);
        // Cursor at a split boundary sits before the next row's first char.
        let boundary = view("abcdefghij", 4, 6);
        assert_eq!((boundary.cursor_row, boundary.cursor_offset), (1, 2));
        let before = view("abcdefghij", 3, 6);
        assert_eq!((before.cursor_row, before.cursor_offset), (0, 5));
    }
}
