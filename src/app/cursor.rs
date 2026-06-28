//! Cursor management module for the Zack text editor.
//!
//! This module provides the [`Cursor`] struct which holds the current position
//! within the text buffer and methods to move or set the cursor position based
//! on various user actions. It also defines [`CursorEvent`], which represents
//! all possible cursor-related actions.

use crate::app::{buffer::Buffer, modes::EditorMode, viewport::Viewport};
use crate::event::AppEvent;
use crate::types::position::Position;
use crate::ui::components::editor::Editor;
use crossterm::{
    QueueableCommand,
    cursor::{self, SetCursorStyle},
};
use ratatui::{Frame, layout::Rect};
use std::io::{Write, stdout};

/// Represents the text cursor, tracking its current line and column position.
#[derive(Debug)]
pub struct Cursor {
    position: Position,
}

/// Events that can trigger cursor movement or repositioning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CursorEvent {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    MoveToLineStart,
    MoveToLineEnd,
    MoveToFirstNonBlank,
    MoveWordForward,
    MoveWordBackward,
    MoveWordEnd,
    MoveBigWordForward,
    MoveBigWordBackward,
    MoveBigWordEnd,
    FindForward(char),
    FindBackward(char),
    TillForward(char),
    TillBackward(char),
    MoveParagraphBackward,
    MoveParagraphForward,
    MatchBracket,
    MoveToFirstLine,
    MoveToLastLine,
    SetPosition { line: usize, col: usize },
    SetLinePosition(usize),
    SetColPosition(usize),
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

impl Cursor {
    /// Creates a new `Cursor` positioned at the start of the buffer.
    pub fn new() -> Self {
        Self {
            position: Position::new(0, 0),
        }
    }

    pub fn position(&self) -> Position {
        self.position
    }

    /// Handles a `CursorEvent`, possibly adjusting the cursor's position.
    /// Returns any follow-up `AppEvent`s.
    pub fn handle_event(&mut self, event: CursorEvent, buffer: &Buffer) -> Vec<AppEvent> {
        let mut events = vec![];

        match event {
            CursorEvent::MoveLeft => events.extend(self.move_left()),
            CursorEvent::MoveRight => events.extend(self.move_right(buffer)),
            CursorEvent::MoveUp => events.extend(self.move_up(buffer)),
            CursorEvent::MoveDown => events.extend(self.move_down(buffer)),
            CursorEvent::MoveToLineStart => events.extend(self.move_to_line_start()),
            CursorEvent::MoveToLineEnd => events.extend(self.move_to_line_end(buffer)),
            CursorEvent::MoveToFirstNonBlank => events.extend(self.move_to_first_non_blank(buffer)),
            CursorEvent::MoveWordForward => {
                events.extend(self.move_word_forward(buffer, WordBoundary::Small))
            }
            CursorEvent::MoveWordBackward => {
                events.extend(self.move_word_backward(buffer, WordBoundary::Small))
            }
            CursorEvent::MoveWordEnd => {
                events.extend(self.move_word_end(buffer, WordBoundary::Small))
            }
            CursorEvent::MoveBigWordForward => {
                events.extend(self.move_word_forward(buffer, WordBoundary::Big))
            }
            CursorEvent::MoveBigWordBackward => {
                events.extend(self.move_word_backward(buffer, WordBoundary::Big))
            }
            CursorEvent::MoveBigWordEnd => {
                events.extend(self.move_word_end(buffer, WordBoundary::Big))
            }
            CursorEvent::FindForward(ch) => events.extend(self.find_forward(buffer, ch)),
            CursorEvent::FindBackward(ch) => events.extend(self.find_backward(buffer, ch)),
            CursorEvent::TillForward(ch) => events.extend(self.till_forward(buffer, ch)),
            CursorEvent::TillBackward(ch) => events.extend(self.till_backward(buffer, ch)),
            CursorEvent::MoveParagraphBackward => {
                events.extend(self.move_paragraph_backward(buffer))
            }
            CursorEvent::MoveParagraphForward => events.extend(self.move_paragraph_forward(buffer)),
            CursorEvent::MatchBracket => events.extend(self.match_bracket(buffer)),
            CursorEvent::MoveToFirstLine => events.extend(self.move_to_first_line()),
            CursorEvent::MoveToLastLine => events.extend(self.move_to_last_line(buffer)),
            CursorEvent::SetColPosition(col) => events.extend(self.set_col_position(col, buffer)),
            CursorEvent::SetLinePosition(line) => {
                events.extend(self.set_line_position(line, buffer))
            }
            CursorEvent::SetPosition { line, col } => {
                events.extend(self.set_position(line, col, buffer))
            }
        }

        events
    }

    /// Renders the cursor at the correct screen position with appropriate style.
    ///
    /// Returns an error when the terminal rejects cursor styling (e.g. disconnected
    /// stdout). Callers should log and continue — the frame is already drawn.
    pub fn render_cursor(
        &self,
        frame: &mut Frame,
        current_mode: EditorMode,
        title: &str,
        mode_label: &str,
        viewport: &Viewport,
    ) -> std::io::Result<()> {
        let cursor_position =
            self.calculate_cursor_position(frame.area(), title, mode_label, viewport);

        let mut stdout = stdout();
        frame.set_cursor_position(cursor_position);
        stdout.queue(self.set_cursor_style(current_mode))?;
        stdout.flush()
    }

    fn move_left(&mut self) -> Vec<AppEvent> {
        if self.position.col > 0 {
            self.position.col -= 1;
        }

        vec![]
    }

    fn move_right(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let max_col = buffer.max_visible_col(&self.position);

        if self.position.col < max_col {
            self.position.col += 1;
        }

        vec![]
    }

    fn move_up(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        if self.position.line > 0 {
            self.position.line -= 1;
            self.position.col = buffer.clamp_col_position(&self.position);
        }

        vec![]
    }

    fn move_down(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let total_lines = buffer.len_lines();

        if self.position.line + 1 < total_lines {
            self.position.line += 1;
            self.position.col = buffer.clamp_col_position(&self.position);
        }

        vec![]
    }

    fn move_to_line_start(&mut self) -> Vec<AppEvent> {
        self.position.col = 0;

        vec![]
    }

    fn move_to_line_end(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position.col = buffer.max_visible_col(&self.position);

        vec![]
    }

    fn move_to_first_non_blank(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position.col = buffer.first_non_blank_col(self.position.line);

        vec![]
    }

    fn move_to_first_line(&mut self) -> Vec<AppEvent> {
        self.position.line = 0;
        self.position.col = 0;

        vec![]
    }

    fn move_to_last_line(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let last_line = buffer.len_lines().saturating_sub(1);
        self.position.line = last_line;
        self.position.col = buffer.clamp_col_position(&self.position);

        vec![]
    }

    fn move_word_forward(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(next) = find_next_word_start(buffer, self.position, kind) {
            self.position = next;
        }

        vec![]
    }

    fn move_word_backward(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(prev) = find_prev_word_start(buffer, self.position, kind) {
            self.position = prev;
        }

        vec![]
    }

    fn move_word_end(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(end) = find_next_word_end(buffer, self.position, kind) {
            self.position = end;
        }

        vec![]
    }

    fn find_forward(&mut self, buffer: &Buffer, ch: char) -> Vec<AppEvent> {
        if let Some(found) = buffer.find_char_forward_on_line(self.position, ch) {
            self.position = found;
        }

        vec![]
    }

    fn find_backward(&mut self, buffer: &Buffer, ch: char) -> Vec<AppEvent> {
        if let Some(found) = buffer.find_char_backward_on_line(self.position, ch) {
            self.position = found;
        }

        vec![]
    }

    fn till_forward(&mut self, buffer: &Buffer, ch: char) -> Vec<AppEvent> {
        if let Some(found) = buffer.find_char_forward_on_line(self.position, ch)
            && found.col > 0
        {
            self.position = Position::new(found.line, found.col - 1);
        }

        vec![]
    }

    fn till_backward(&mut self, buffer: &Buffer, ch: char) -> Vec<AppEvent> {
        if let Some(found) = buffer.find_char_backward_on_line(self.position, ch) {
            self.position = Position::new(found.line, found.col + 1);
        }

        vec![]
    }

    fn move_paragraph_backward(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position.line = paragraph_start_line(buffer, self.position.line);
        self.position.col = buffer.clamp_col_position(&self.position);

        vec![]
    }

    fn move_paragraph_forward(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position.line = paragraph_forward_line(buffer, self.position.line);
        self.position.col = buffer.clamp_col_position(&self.position);

        vec![]
    }

    fn match_bracket(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        if let Some(matched) = find_matching_bracket(buffer, self.position) {
            self.position = matched;
        }

        vec![]
    }

    fn set_position(&mut self, line: usize, col: usize, buffer: &Buffer) -> Vec<AppEvent> {
        self.set_line_position(line, buffer);
        self.set_col_position(col, buffer);

        vec![]
    }

    fn set_line_position(&mut self, line: usize, buffer: &Buffer) -> Vec<AppEvent> {
        let total_lines = buffer.len_lines().saturating_sub(1);

        self.position.line = line.min(total_lines);
        self.position.col = buffer.clamp_col_position(&self.position);

        vec![]
    }

    fn set_col_position(&mut self, col: usize, buffer: &Buffer) -> Vec<AppEvent> {
        let max_col = buffer.max_visible_col(&self.position);
        self.position.col = col.min(max_col);

        vec![]
    }

    fn set_cursor_style(&self, current_mode: EditorMode) -> SetCursorStyle {
        match current_mode {
            EditorMode::Insert => cursor::SetCursorStyle::SteadyBar,
            _ => cursor::SetCursorStyle::SteadyBlock,
        }
    }

    /// Calculates the actual terminal coordinates where the cursor should appear.
    pub(crate) fn calculate_cursor_position(
        &self,
        area: Rect,
        title: &str,
        mode_label: &str,
        viewport: &Viewport,
    ) -> ratatui::layout::Position {
        let text_area = Editor::content_area(area, title, mode_label);

        let screen_line = self.position.line.saturating_sub(viewport.scroll_top);
        let screen_col = self.position.col.saturating_sub(viewport.scroll_left);

        ratatui::layout::Position {
            x: text_area.x + screen_col as u16,
            y: text_area.y + screen_line as u16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WordBoundary {
    Small,
    Big,
}

fn is_word_char_for(kind: WordBoundary, c: char) -> bool {
    match kind {
        WordBoundary::Small => c.is_alphanumeric() || c == '_',
        WordBoundary::Big => !c.is_whitespace(),
    }
}

fn is_word_start_for(buffer: &Buffer, position: Position, kind: WordBoundary) -> bool {
    buffer
        .char_at(&position)
        .is_some_and(|c| is_word_char_for(kind, c))
        && (position.col == 0
            || buffer
                .char_at(&Position::new(position.line, position.col - 1))
                .is_none_or(|c| !is_word_char_for(kind, c)))
}

fn is_word_end_for(buffer: &Buffer, position: Position, kind: WordBoundary) -> bool {
    buffer
        .char_at(&position)
        .is_some_and(|c| is_word_char_for(kind, c))
        && buffer.step_forward(position).is_none_or(|next| {
            buffer
                .char_at(&next)
                .is_none_or(|c| !is_word_char_for(kind, c))
        })
}

fn find_next_word_start(buffer: &Buffer, from: Position, kind: WordBoundary) -> Option<Position> {
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        if is_word_start_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

fn find_prev_word_start(buffer: &Buffer, from: Position, kind: WordBoundary) -> Option<Position> {
    let mut position = from;

    while let Some(prev) = buffer.step_backward(position) {
        position = prev;

        if is_word_start_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

fn find_next_word_end(buffer: &Buffer, from: Position, kind: WordBoundary) -> Option<Position> {
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        if is_word_end_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

fn paragraph_start_line(buffer: &Buffer, from_line: usize) -> usize {
    let current_start = {
        let mut line = from_line;

        while line > 0 && !buffer.is_blank_line(line - 1) {
            line -= 1;
        }

        line
    };

    if current_start < from_line {
        return current_start;
    }

    if current_start == 0 {
        return 0;
    }

    let mut line = current_start.saturating_sub(1);

    while line > 0 && buffer.is_blank_line(line) {
        line -= 1;
    }

    while line > 0 && !buffer.is_blank_line(line - 1) {
        line -= 1;
    }

    line
}

fn paragraph_forward_line(buffer: &Buffer, from_line: usize) -> usize {
    let last_line = buffer.len_lines().saturating_sub(1);
    let mut line = from_line;

    while line < last_line && !buffer.is_blank_line(line) {
        line += 1;
    }

    while line < last_line && buffer.is_blank_line(line) {
        line += 1;
    }

    if line > from_line {
        return line.min(last_line);
    }

    let mut next = from_line.saturating_add(1);

    while next < last_line && buffer.is_blank_line(next) {
        next += 1;
    }

    next.min(last_line)
}

fn bracket_pair(c: char) -> Option<(char, char)> {
    match c {
        '(' | ')' => Some(('(', ')')),
        '[' | ']' => Some(('[', ']')),
        '{' | '}' => Some(('{', '}')),
        _ => None,
    }
}

fn is_open_bracket(c: char) -> bool {
    matches!(c, '(' | '[' | '{')
}

fn find_matching_bracket(buffer: &Buffer, from: Position) -> Option<Position> {
    let ch = buffer.char_at(&from)?;
    let (open, close) = bracket_pair(ch)?;

    if is_open_bracket(ch) {
        find_closing_bracket(buffer, from, open, close)
    } else {
        find_opening_bracket(buffer, from, open, close)
    }
}

fn find_closing_bracket(
    buffer: &Buffer,
    from: Position,
    open: char,
    close: char,
) -> Option<Position> {
    let mut depth = 0;
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        match buffer.char_at(&position) {
            Some(c) if c == open => depth += 1,
            Some(c) if c == close => {
                if depth == 0 {
                    return Some(position);
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    None
}

fn find_opening_bracket(
    buffer: &Buffer,
    from: Position,
    open: char,
    close: char,
) -> Option<Position> {
    let mut depth = 0;
    let mut position = from;

    while let Some(prev) = buffer.step_backward(position) {
        position = prev;

        match buffer.char_at(&position) {
            Some(c) if c == close => depth += 1,
            Some(c) if c == open => {
                if depth == 0 {
                    return Some(position);
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;

    fn buffer_with_lines(lines: &[&str]) -> Buffer {
        let joined = lines.join("\n");
        Buffer::new(joined)
    }

    #[test]
    fn should_move_right_until_end_of_line() {
        let buffer = buffer_with_lines(&["abc"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position.col, 1);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position.col, 2);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position.col, 3);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position.col, 3, "Should not move past end of line");
    }

    #[test]
    fn should_move_left_and_stop_at_start() {
        let buffer = buffer_with_lines(&["abc"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 2;

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position.col, 1);

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position.col, 0);

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position.col, 0, "Should not go below column 0");
    }

    #[test]
    fn should_move_down_and_up_across_lines_and_clamp_column() {
        let buffer = buffer_with_lines(&["abc", "d", "efg"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 2;

        cursor.handle_event(CursorEvent::MoveDown, &buffer);
        assert_eq!(cursor.position.line, 1);
        assert_eq!(cursor.position.col, 1, "Should clamp to line 1's max col");

        cursor.handle_event(CursorEvent::MoveDown, &buffer);
        assert_eq!(cursor.position.line, 2);
        assert_eq!(cursor.position.col, 1);

        cursor.handle_event(CursorEvent::MoveUp, &buffer);
        assert_eq!(cursor.position.line, 1);
        assert_eq!(cursor.position.col, 1);

        cursor.handle_event(CursorEvent::MoveUp, &buffer);
        assert_eq!(cursor.position.line, 0);
        assert_eq!(cursor.position.col, 1);
    }

    #[test]
    fn should_move_to_line_start_and_end() {
        let buffer = buffer_with_lines(&["abcd"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 2;

        cursor.handle_event(CursorEvent::MoveToLineStart, &buffer);
        assert_eq!(cursor.position.col, 0);

        cursor.handle_event(CursorEvent::MoveToLineEnd, &buffer);
        assert_eq!(cursor.position.col, 4);
    }

    #[test]
    fn should_set_position_within_bounds_and_clamp_if_needed() {
        let buffer = buffer_with_lines(&["123", "4567"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::SetPosition { line: 5, col: 99 }, &buffer);
        assert_eq!(cursor.position.line, 1);
        assert_eq!(cursor.position.col, 4);
    }

    #[test]
    fn should_move_to_first_non_blank_on_caret() {
        let buffer = buffer_with_lines(&["  hello"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 5;

        cursor.handle_event(CursorEvent::MoveToFirstNonBlank, &buffer);

        assert_eq!(cursor.position.col, 2);
    }

    #[test]
    fn should_move_word_forward_to_next_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveWordForward, &buffer);

        assert_eq!(cursor.position, Position::new(0, 6));
    }

    #[test]
    fn should_move_word_backward_to_previous_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 8;

        cursor.handle_event(CursorEvent::MoveWordBackward, &buffer);

        assert_eq!(cursor.position, Position::new(0, 6));
    }

    #[test]
    fn should_move_word_end_to_end_of_current_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveWordEnd, &buffer);

        assert_eq!(cursor.position, Position::new(0, 4));
    }

    #[test]
    fn should_move_to_first_line_on_gg_event() {
        let buffer = buffer_with_lines(&["a", "b", "c"]);
        let mut cursor = Cursor::new();
        cursor.position = Position::new(2, 1);

        cursor.handle_event(CursorEvent::MoveToFirstLine, &buffer);

        assert_eq!(cursor.position, Position::new(0, 0));
    }

    #[test]
    fn should_move_to_last_line_preserving_column_when_possible() {
        let buffer = buffer_with_lines(&["abc", "d", "efg"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 2;

        cursor.handle_event(CursorEvent::MoveToLastLine, &buffer);

        assert_eq!(cursor.position.line, 2);
        assert_eq!(cursor.position.col, 2);
    }

    #[test]
    fn should_move_big_word_forward_over_punctuation() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveBigWordForward, &buffer);

        assert_eq!(cursor.position, Position::new(0, 7));
    }

    #[test]
    fn should_find_forward_on_same_line() {
        let buffer = buffer_with_lines(&["foo bar baz"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::FindForward('b'), &buffer);

        assert_eq!(cursor.position, Position::new(0, 4));
    }

    #[test]
    fn should_find_backward_on_same_line() {
        let buffer = buffer_with_lines(&["foo bar baz"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 8;

        cursor.handle_event(CursorEvent::FindBackward('b'), &buffer);

        assert_eq!(cursor.position, Position::new(0, 4));
    }

    #[test]
    fn should_till_forward_before_target_char() {
        let buffer = buffer_with_lines(&["foo bar"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::TillForward('b'), &buffer);

        assert_eq!(cursor.position, Position::new(0, 3));
    }

    #[test]
    fn should_move_paragraph_backward_to_previous_block() {
        let buffer = buffer_with_lines(&["para1", "", "para2", "line2"]);
        let mut cursor = Cursor::new();
        cursor.position = Position::new(3, 2);

        cursor.handle_event(CursorEvent::MoveParagraphBackward, &buffer);

        assert_eq!(cursor.position.line, 2);
    }

    #[test]
    fn should_move_paragraph_forward_to_next_block() {
        let buffer = buffer_with_lines(&["para1", "line2", "", "para2"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveParagraphForward, &buffer);

        assert_eq!(cursor.position.line, 3);
    }

    #[test]
    fn should_match_closing_bracket_with_percent() {
        let buffer = buffer_with_lines(&["(hello)"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MatchBracket, &buffer);

        assert_eq!(cursor.position, Position::new(0, 6));
    }

    #[test]
    fn should_match_opening_bracket_with_percent() {
        let buffer = buffer_with_lines(&["(hello)"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 6;

        cursor.handle_event(CursorEvent::MatchBracket, &buffer);

        assert_eq!(cursor.position, Position::new(0, 0));
    }

    #[test]
    fn should_move_big_word_backward_to_previous_word() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 11;

        cursor.handle_event(CursorEvent::MoveBigWordBackward, &buffer);

        assert_eq!(cursor.position, Position::new(0, 7));
    }

    #[test]
    fn should_move_big_word_end_to_end_of_current_word() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveBigWordEnd, &buffer);

        assert_eq!(cursor.position, Position::new(0, 5));
    }

    #[test]
    fn should_till_backward_after_target_char() {
        let buffer = buffer_with_lines(&["foo bar"]);
        let mut cursor = Cursor::new();
        cursor.position.col = 6;

        cursor.handle_event(CursorEvent::TillBackward('b'), &buffer);

        assert_eq!(cursor.position, Position::new(0, 5));
    }

    #[test]
    fn should_offset_screen_position_by_viewport_scroll() {
        use crate::app::viewport::Viewport;

        let cursor = Cursor {
            position: Position::new(10, 20),
        };
        let viewport = Viewport {
            scroll_top: 5,
            scroll_left: 3,
        };
        let area = ratatui::layout::Rect::new(0, 0, 80, 24);
        let pos = cursor.calculate_cursor_position(area, "file.txt", "normal", &viewport);

        assert_eq!(pos.x, 18);
        assert_eq!(pos.y, 6);
    }
}
