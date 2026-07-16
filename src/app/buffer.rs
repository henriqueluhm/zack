//! Rope-backed text buffer and [`BufferEvent`] edit operations.

use crate::{
    event::{AppEvent, CursorEvent},
    types::position::Position,
};
use ropey::{Rope, iter::Lines};

/// Represents the main text buffer for editing, backed by a `Rope` for efficient operations.
#[derive(Debug)]
pub struct Buffer {
    rope: Rope,
}

/// Describes high-level buffer modification events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BufferEvent {
    /// Inserts a character at a given position.
    InsertChar { ch: char, position: Position },

    /// Inserts a string at a given position (paste).
    InsertText { text: String, position: Position },

    /// Deletes a character at a given position.
    DeleteChar { position: Position },

    /// Deletes the character under the cursor (normal-mode `x`).
    DeleteForwardChar { position: Position },

    /// Deletes an entire line (`dd`).
    DeleteLine { line: usize },

    /// Inserts a new line at a given position.
    InsertNewline { position: Position },

    /// Opens a new empty line below `line` (normal-mode `o`).
    OpenLineBelow { line: usize },

    /// Opens a new empty line above `line` (normal-mode `O`).
    OpenLineAbove { line: usize },
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new(String::from(""))
    }
}

impl Buffer {
    /// Creates a new buffer with the given initial text content.
    pub fn new(initial_text: String) -> Self {
        Self {
            rope: Rope::from_str(&initial_text),
        }
    }

    /// Returns the full buffer text (used in tests; kept for full-text export).
    #[allow(dead_code)]
    pub fn content(&self) -> String {
        self.rope.to_string()
    }

    /// Returns whether the buffer ends with a newline character.
    pub fn ends_with_newline(&self) -> bool {
        let len = self.rope.len_chars();
        len > 0 && self.rope.char(len - 1) == '\n'
    }

    /// Replaces the entire buffer contents (used in tests).
    #[allow(dead_code)]
    pub fn set_content(&mut self, text: String) {
        self.rope = Rope::from_str(&text);
    }

    /// Handles a `BufferEvent` and returns the resulting `AppEvent`s.
    pub fn handle_event(&mut self, event: BufferEvent) -> Vec<AppEvent> {
        let mut events = vec![];

        match event {
            BufferEvent::OpenLineBelow { line } => {
                events.extend(self.open_line_below(line));
            }
            BufferEvent::OpenLineAbove { line } => {
                events.extend(self.open_line_above(line));
            }
            BufferEvent::InsertChar { ch, position } => {
                events.extend(self.insert_char(ch, position));
            }
            BufferEvent::InsertText { text, position } => {
                events.extend(self.insert_text(text, position));
            }
            BufferEvent::DeleteChar { position } => events.extend(self.delete_char(position)),
            BufferEvent::DeleteForwardChar { position } => {
                events.extend(self.delete_forward_char(position))
            }
            BufferEvent::DeleteLine { line } => events.extend(self.delete_line(line)),
            BufferEvent::InsertNewline { position } => {
                events.extend(self.insert_new_line(position))
            }
        }

        events
    }

    pub fn len_lines(&self) -> usize {
        self.rope.len_lines()
    }

    /// Returns the buffer size in bytes (UTF-8).
    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Clamps a column position to the visible max column of the given line.
    pub fn clamp_col_position(&self, position: &Position) -> usize {
        position.col().min(self.max_visible_col(position))
    }

    /// Returns the maximum visible column in a given line, accounting for trailing newline.
    pub fn max_visible_col(&self, position: &Position) -> usize {
        let rope_line = self.rope.line(position.line());
        let len = rope_line.len_chars();

        if len == 0 {
            return 0;
        }

        let last_char = rope_line.char(len.saturating_sub(1));

        if last_char == '\n' { len - 1 } else { len }
    }

    pub fn lines(&self) -> Lines<'_> {
        self.rope.lines()
    }

    /// Returns one rope line as a string (includes trailing `\n` when present in the rope).
    pub fn line_text(&self, line: usize) -> String {
        self.rope.line(line).to_string()
    }

    /// Cheap structural clone of the backing rope for undo snapshots.
    pub fn rope_snapshot(&self) -> Rope {
        self.rope.clone()
    }

    /// Replaces buffer contents from a rope snapshot (no re-parse).
    pub fn restore_rope(&mut self, rope: Rope) {
        self.rope = rope;
    }

    /// Returns a line's text for yanking, always with a trailing newline.
    pub fn line_yank_text(&self, line: usize) -> String {
        let mut text = self.rope.line(line).to_string();

        if !text.ends_with('\n') {
            text.push('\n');
        }

        text
    }

    /// Returns the character at a buffer position, if one exists.
    pub fn char_at(&self, position: &Position) -> Option<char> {
        let line = self.rope.line(position.line());

        if position.col() >= line.len_chars() {
            return None;
        }

        Some(line.char(position.col()))
    }

    /// Returns the column of the first non-whitespace character on a line.
    pub fn first_non_blank_col(&self, line: usize) -> usize {
        let max_col = self.max_visible_col(&Position::new(line, 0));

        for col in 0..max_col {
            if !self
                .char_at(&Position::new(line, col))
                .is_some_and(|c| c.is_whitespace())
            {
                return col;
            }
        }

        max_col
    }

    /// Steps one character forward, crossing lines. Returns `None` at end of buffer.
    pub fn step_forward(&self, position: Position) -> Option<Position> {
        let max_col = self.max_visible_col(&position);

        if position.col() < max_col {
            return Some(Position::new(position.line(), position.col() + 1));
        }

        let next_line = position.line() + 1;

        if next_line < self.len_lines() {
            Some(Position::new(next_line, 0))
        } else {
            None
        }
    }

    /// Steps one character backward. Returns `None` at start of buffer.
    pub fn step_backward(&self, position: Position) -> Option<Position> {
        if position.col() > 0 {
            return Some(Position::new(position.line(), position.col() - 1));
        }

        if position.line() > 0 {
            let prev_line = position.line() - 1;
            let max_col = self.max_visible_col(&Position::new(prev_line, 0));

            Some(Position::new(prev_line, max_col))
        } else {
            None
        }
    }

    /// Returns true when a line contains no visible characters.
    pub fn is_blank_line(&self, line: usize) -> bool {
        self.max_visible_col(&Position::new(line, 0)) == 0
    }

    /// Finds `target` forward on the same line from `from` (exclusive of `from.col()`).
    pub fn find_char_forward_on_line(&self, from: Position, target: char) -> Option<Position> {
        let max_col = self.max_visible_col(&from);

        for col in from.col() + 1..max_col {
            if self.char_at(&Position::new(from.line(), col)) == Some(target) {
                return Some(Position::new(from.line(), col));
            }
        }

        None
    }

    /// Finds `target` backward on the same line from `from`.
    pub fn find_char_backward_on_line(&self, from: Position, target: char) -> Option<Position> {
        for col in (0..from.col()).rev() {
            if self.char_at(&Position::new(from.line(), col)) == Some(target) {
                return Some(Position::new(from.line(), col));
            }
        }

        None
    }

    /// Calculates the character index in the rope from a `Position`.
    fn calculate_char_index(&self, position: Position) -> usize {
        let line_start = self.rope.line_to_char(position.line());
        let line_len = self.rope.line(position.line()).len_chars();

        let clamped_col = position.col().min(line_len);

        line_start + clamped_col
    }

    /// Inserts a character at the given position and emits a cursor move.
    fn insert_char(&mut self, char: char, position: Position) -> Vec<AppEvent> {
        let char_index = self.calculate_char_index(position);
        self.rope.insert_char(char_index, char);

        vec![AppEvent::Cursor(CursorEvent::MoveRight)]
    }

    /// Inserts a string at the given position and moves the cursor to the end of the insert.
    fn insert_text(&mut self, text: String, position: Position) -> Vec<AppEvent> {
        if text.is_empty() {
            return vec![];
        }

        let char_index = self.calculate_char_index(position);
        self.rope.insert(char_index, &text);

        let end = cursor_after_text(position, &text);

        vec![AppEvent::Cursor(CursorEvent::SetPosition {
            line: end.line(),
            col: end.col(),
        })]
    }

    /// Deletes a character at the given position and emits appropriate cursor events.
    fn delete_char(&mut self, position: Position) -> Vec<AppEvent> {
        let mut events = vec![];

        if position.col() == 0 && position.line() > 0 {
            self.merge_with_line_above(position, &mut events);
        } else if position.col() > 0 {
            let char_index = self.calculate_char_index(position);

            if char_index > 0 {
                self.rope.remove(char_index - 1..char_index);
                events.push(AppEvent::Cursor(CursorEvent::MoveLeft));
            }
        }

        events
    }

    /// Deletes the character under the cursor; cursor stays in place.
    fn delete_forward_char(&mut self, position: Position) -> Vec<AppEvent> {
        if position.col() >= self.max_visible_col(&position) {
            return vec![];
        }

        let char_index = self.calculate_char_index(position);
        self.rope.remove(char_index..char_index + 1);

        vec![]
    }

    /// Deletes a full line and repositions the cursor to the next line (or previous if last).
    fn delete_line(&mut self, line: usize) -> Vec<AppEvent> {
        let mut events = vec![];

        if self.len_lines() == 1 {
            self.rope = Rope::from_str("");

            events.push(AppEvent::Cursor(CursorEvent::SetPosition {
                line: 0,
                col: 0,
            }));

            return events;
        }

        let line_start = self.rope.line_to_char(line);
        let line_len = self.rope.line(line).len_chars();

        self.rope.remove(line_start..line_start + line_len);

        let new_line = line.min(self.len_lines().saturating_sub(1));

        events.push(AppEvent::Cursor(CursorEvent::SetLinePosition(new_line)));
        events.push(AppEvent::Cursor(CursorEvent::MoveToLineStart));

        events
    }

    /// Inserts a blank line below `line` and moves the cursor there.
    fn open_line_below(&mut self, line: usize) -> Vec<AppEvent> {
        let position = Position::new(line, self.max_visible_col(&Position::new(line, 0)));
        let char_index = self.calculate_char_index(position);

        self.rope.insert(char_index, "\n");

        vec![
            AppEvent::Cursor(CursorEvent::SetLinePosition(line + 1)),
            AppEvent::Cursor(CursorEvent::MoveToLineStart),
        ]
    }

    /// Inserts a blank line above `line` and moves the cursor there.
    fn open_line_above(&mut self, line: usize) -> Vec<AppEvent> {
        let char_index = self.calculate_char_index(Position::new(line, 0));
        self.rope.insert(char_index, "\n");

        vec![AppEvent::Cursor(CursorEvent::MoveToLineStart)]
    }

    /// Merges the current line with the previous one (when deleting at column 0).
    fn merge_with_line_above(&mut self, position: Position, events: &mut Vec<AppEvent>) {
        let prev_line_len = self.rope.line(position.line() - 1).len_chars();

        let char_index = self.calculate_char_index(Position::new(position.line(), 0));

        if char_index > 0 {
            self.rope.remove(char_index - 1..char_index);

            let col_pos = if prev_line_len == 0 {
                0
            } else {
                prev_line_len - 1
            };

            events.push(AppEvent::Cursor(CursorEvent::SetLinePosition(
                position.line() - 1,
            )));
            events.push(AppEvent::Cursor(CursorEvent::SetColPosition(col_pos)));
        }
    }

    /// Inserts a newline character at the given position and emits appropriate cursor movement.
    fn insert_new_line(&mut self, position: Position) -> Vec<AppEvent> {
        let mut events = vec![];

        let char_index = self.calculate_char_index(position);

        self.rope.insert(char_index, "\n");

        events.push(AppEvent::Cursor(CursorEvent::MoveDown));
        events.push(AppEvent::Cursor(CursorEvent::MoveToLineStart));

        events
    }
}

fn cursor_after_text(start: Position, text: &str) -> Position {
    let mut line = start.line();
    let mut col = start.col();

    for ch in text.chars() {
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }

    Position::new(line, col)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::CursorEvent;

    fn pos(line: usize, col: usize) -> Position {
        Position::new(line, col)
    }

    fn create_buffer_with_text(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_return_line_with_trailing_newline_for_yank() {
        let buffer = create_buffer_with_text("alpha\nbeta\ngamma");

        assert_eq!(buffer.line_yank_text(0), "alpha\n");
        assert_eq!(buffer.line_yank_text(1), "beta\n");
        assert_eq!(buffer.line_yank_text(2), "gamma\n");
    }

    #[test]
    fn should_insert_text_at_position_and_move_cursor_to_end() {
        let mut buffer = create_buffer_with_text("Hello, Zack!");

        let events = buffer.handle_event(BufferEvent::InsertText {
            text: String::from(" world"),
            position: pos(0, 5),
        });

        assert_eq!(buffer.content(), "Hello world, Zack!");
        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::SetPosition {
                line: 0,
                col: 11,
            })]
        );
    }

    #[test]
    fn should_insert_multiline_text_and_move_cursor_to_end() {
        let mut buffer = create_buffer_with_text("ab");

        let events = buffer.handle_event(BufferEvent::InsertText {
            text: String::from("c\nde"),
            position: pos(0, 1),
        });

        assert_eq!(buffer.content(), "ac\ndeb");
        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::SetPosition {
                line: 1,
                col: 2,
            })]
        );
    }

    #[test]
    fn should_noop_when_inserting_empty_text() {
        let mut buffer = create_buffer_with_text("hello");

        let events = buffer.handle_event(BufferEvent::InsertText {
            text: String::from(""),
            position: pos(0, 2),
        });

        assert_eq!(buffer.content(), "hello");
        assert!(events.is_empty());
    }

    #[test]
    fn should_insert_character_at_correct_position() {
        let mut buffer = create_buffer_with_text("Hello, Zack!");

        let events = buffer.handle_event(BufferEvent::InsertChar {
            ch: 'x',
            position: pos(0, 0),
        });

        let text = buffer.content();

        assert_eq!(text, "xHello, Zack!");
        assert_eq!(events, vec![AppEvent::Cursor(CursorEvent::MoveRight)]);
    }

    #[test]
    fn should_insert_newline_and_push_text_to_next_line() {
        let mut buffer = create_buffer_with_text("Hello, Zack!");

        let events = buffer.handle_event(BufferEvent::InsertNewline {
            position: pos(0, 5),
        });

        let lines: Vec<_> = buffer.lines().map(|l| l.to_string()).collect();

        assert_eq!(lines[0], "Hello\n");

        assert!(lines[1].starts_with(", Zack!"));
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::MoveDown)));
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::MoveToLineStart)));
    }

    #[test]
    fn should_delete_character_before_cursor() {
        let mut buffer = create_buffer_with_text("Hello, Zack!");

        buffer.handle_event(BufferEvent::DeleteChar {
            position: pos(0, 1),
        });

        let text = buffer.content();

        assert_eq!(text, "ello, Zack!");
    }

    #[test]
    fn should_merge_lines_when_deleting_at_start_of_line() {
        let mut buffer = create_buffer_with_text("Hello\nWorld");

        let events = buffer.handle_event(BufferEvent::DeleteChar {
            position: pos(1, 0),
        });

        let text = buffer.content();

        assert_eq!(text, "HelloWorld");

        assert!(events.contains(&AppEvent::Cursor(CursorEvent::SetLinePosition(0))));
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::SetColPosition(5)))); // Position after "Hello"
    }

    #[test]
    fn should_clamp_column_to_max_visible() {
        let buffer = create_buffer_with_text("abc");
        let clamped = buffer.clamp_col_position(&Position::new(0, 100));

        assert_eq!(clamped, 3);
    }

    #[test]
    fn should_calculate_correct_char_index() {
        let buffer = create_buffer_with_text("abc\ndef");
        let index = buffer.calculate_char_index(Position::new(1, 2));

        // Index 0–2 = "abc" (line 0, +1 for \n), line 1 starts at char 4
        assert_eq!(index, 6); // "abc\n" = 4, "de" = index 4 + 2
    }

    #[test]
    fn should_return_number_of_lines() {
        let buffer = create_buffer_with_text("line1\nline2\nline3");

        assert_eq!(buffer.len_lines(), 3);
    }

    #[test]
    fn should_find_first_non_blank_column() {
        let buffer = create_buffer_with_text("  hello");

        assert_eq!(buffer.first_non_blank_col(0), 2);
    }

    #[test]
    fn should_step_forward_across_lines() {
        let buffer = create_buffer_with_text("ab\ncd");
        let start = pos(0, 2);

        assert_eq!(buffer.step_forward(start), Some(pos(1, 0)));
    }

    #[test]
    fn should_step_backward_across_lines() {
        let buffer = create_buffer_with_text("ab\ncd");
        let start = pos(1, 0);

        assert_eq!(buffer.step_backward(start), Some(pos(0, 2)));
    }

    #[test]
    fn should_delete_char_under_cursor_with_delete_forward_char() {
        let mut buffer = create_buffer_with_text("hello");

        buffer.handle_event(BufferEvent::DeleteForwardChar {
            position: pos(0, 1),
        });

        assert_eq!(buffer.content(), "hllo");
    }

    #[test]
    fn should_delete_entire_line_with_delete_line() {
        let mut buffer = create_buffer_with_text("alpha\nbeta\ngamma");

        let events = buffer.handle_event(BufferEvent::DeleteLine { line: 1 });

        assert_eq!(buffer.content(), "alpha\ngamma");
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::SetLinePosition(1))));
    }

    #[test]
    fn should_clear_buffer_when_deleting_only_line() {
        let mut buffer = create_buffer_with_text("only");

        buffer.handle_event(BufferEvent::DeleteLine { line: 0 });

        assert_eq!(buffer.content(), "");
    }

    #[test]
    fn should_find_char_forward_on_same_line() {
        let buffer = create_buffer_with_text("hello world");

        assert_eq!(
            buffer.find_char_forward_on_line(pos(0, 0), 'w'),
            Some(pos(0, 6))
        );
    }

    #[test]
    fn should_find_char_backward_on_same_line() {
        let buffer = create_buffer_with_text("hello world");

        assert_eq!(
            buffer.find_char_backward_on_line(pos(0, 8), 'w'),
            Some(pos(0, 6))
        );
    }

    #[test]
    fn should_replace_content_with_set_content() {
        let mut buffer = create_buffer_with_text("hello");

        buffer.set_content(String::from("world"));

        assert_eq!(buffer.content(), "world");
    }

    #[test]
    fn should_open_blank_line_below_current_line() {
        let mut buffer = create_buffer_with_text("hello\nworld");

        let events = buffer.handle_event(BufferEvent::OpenLineBelow { line: 0 });

        assert_eq!(buffer.content(), "hello\n\nworld");
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::SetLinePosition(1))));
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::MoveToLineStart)));
    }

    #[test]
    fn should_open_blank_line_above_current_line() {
        let mut buffer = create_buffer_with_text("hello\nworld");

        let events = buffer.handle_event(BufferEvent::OpenLineAbove { line: 1 });

        assert_eq!(buffer.content(), "hello\n\nworld");
        assert!(events.contains(&AppEvent::Cursor(CursorEvent::MoveToLineStart)));
    }

    #[test]
    fn should_open_blank_line_below_on_empty_buffer() {
        let mut buffer = create_buffer_with_text("");

        buffer.handle_event(BufferEvent::OpenLineBelow { line: 0 });

        assert_eq!(buffer.content(), "\n");
    }

    #[test]
    fn should_report_trailing_newline_via_ends_with_newline() {
        let with_newline = create_buffer_with_text("hello\n");
        let without_newline = create_buffer_with_text("hello");

        assert!(with_newline.ends_with_newline());
        assert!(!without_newline.ends_with_newline());
    }

    #[test]
    #[ignore = "manual perf baseline — not a correctness test"]
    fn perf_baseline_full_content_clone_on_large_buffer() {
        use std::time::Instant;

        const SIZE_MB: usize = 10;
        let text = "x".repeat(SIZE_MB * 1024 * 1024);
        let buffer = create_buffer_with_text(&text);

        let content_start = Instant::now();
        let _ = buffer.content();
        let content_elapsed = content_start.elapsed();

        let snapshot_start = Instant::now();
        let _ = buffer.rope_snapshot();
        let snapshot_elapsed = snapshot_start.elapsed();

        eprintln!(
            "10MB buffer — content(): {content_elapsed:?}, rope_snapshot(): {snapshot_elapsed:?}"
        );
    }
}
