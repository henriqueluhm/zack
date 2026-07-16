//! Cursor management module for the Zack text editor.
//!
//! This module provides the [`Cursor`] struct which holds the current position
//! within the text buffer and methods to move or set the cursor position based
//! on various user actions. It also defines [`CursorEvent`], which represents
//! all possible cursor-related actions.

mod motions;
mod render;

use crate::app::{buffer::Buffer, modes::EditorMode, viewport::Viewport};
use crate::event::AppEvent;
use crate::types::position::Position;
use motions::word::WordBoundary;
use ratatui::Frame;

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
    HalfPageDown,
    HalfPageUp,
    ScrollLineCenter,
    ScrollLineTop,
    ScrollLineBottom,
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

    /// Shifts the cursor by `delta` lines (negative = up), clamped to buffer bounds.
    pub(crate) fn move_line_by(&mut self, delta: i32, buffer: &Buffer) {
        let last_line = buffer.len_lines().saturating_sub(1);
        let line = if delta >= 0 {
            self.position
                .line()
                .saturating_add(delta as usize)
                .min(last_line)
        } else {
            self.position.line().saturating_sub((-delta) as usize)
        };
        let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
        self.position = Position::new(line, col);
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
            CursorEvent::HalfPageDown
            | CursorEvent::HalfPageUp
            | CursorEvent::ScrollLineCenter
            | CursorEvent::ScrollLineTop
            | CursorEvent::ScrollLineBottom => {}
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
        text_area: ratatui::layout::Rect,
        viewport: &Viewport,
    ) -> std::io::Result<()> {
        render::render_cursor(self, frame, current_mode, text_area, viewport)
    }

    fn move_left(&mut self) -> Vec<AppEvent> {
        if self.position.col() > 0 {
            self.position = Position::new(self.position.line(), self.position.col() - 1);
        }

        vec![]
    }

    fn move_right(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let max_col = buffer.max_visible_col(&self.position);

        if self.position.col() < max_col {
            self.position = Position::new(self.position.line(), self.position.col() + 1);
        }

        vec![]
    }

    fn move_up(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        if self.position.line() > 0 {
            let line = self.position.line() - 1;
            let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
            self.position = Position::new(line, col);
        }

        vec![]
    }

    fn move_down(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let total_lines = buffer.len_lines();

        if self.position.line() + 1 < total_lines {
            let line = self.position.line() + 1;
            let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
            self.position = Position::new(line, col);
        }

        vec![]
    }

    fn move_to_line_start(&mut self) -> Vec<AppEvent> {
        self.position = Position::new(self.position.line(), 0);

        vec![]
    }

    fn move_to_line_end(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position = Position::new(self.position.line(), buffer.max_visible_col(&self.position));

        vec![]
    }

    fn move_to_first_non_blank(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        self.position = Position::new(
            self.position.line(),
            buffer.first_non_blank_col(self.position.line()),
        );

        vec![]
    }

    fn move_to_first_line(&mut self) -> Vec<AppEvent> {
        self.position = Position::new(0, 0);

        vec![]
    }

    fn move_to_last_line(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let last_line = buffer.len_lines().saturating_sub(1);
        self.position = Position::new(
            last_line,
            buffer.clamp_col_position(&Position::new(last_line, self.position.col())),
        );

        vec![]
    }

    fn move_word_forward(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(next) = motions::word::find_next_word_start(buffer, self.position, kind) {
            self.position = next;
        }

        vec![]
    }

    fn move_word_backward(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(prev) = motions::word::find_prev_word_start(buffer, self.position, kind) {
            self.position = prev;
        }

        vec![]
    }

    fn move_word_end(&mut self, buffer: &Buffer, kind: WordBoundary) -> Vec<AppEvent> {
        if let Some(end) = motions::word::find_next_word_end(buffer, self.position, kind) {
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
            && found.col() > 0
        {
            self.position = Position::new(found.line(), found.col() - 1);
        }

        vec![]
    }

    fn till_backward(&mut self, buffer: &Buffer, ch: char) -> Vec<AppEvent> {
        if let Some(found) = buffer.find_char_backward_on_line(self.position, ch) {
            self.position = Position::new(found.line(), found.col() + 1);
        }

        vec![]
    }

    fn move_paragraph_backward(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let line = motions::paragraph_start_line(buffer, self.position.line());
        let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
        self.position = Position::new(line, col);

        vec![]
    }

    fn move_paragraph_forward(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        let line = motions::paragraph_forward_line(buffer, self.position.line());
        let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
        self.position = Position::new(line, col);

        vec![]
    }

    fn match_bracket(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        if let Some(matched) = motions::bracket::find_matching_bracket(buffer, self.position) {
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
        let line = line.min(total_lines);
        let col = buffer.clamp_col_position(&Position::new(line, self.position.col()));
        self.position = Position::new(line, col);

        vec![]
    }

    fn set_col_position(&mut self, col: usize, buffer: &Buffer) -> Vec<AppEvent> {
        let max_col = buffer.max_visible_col(&self.position);
        self.position = Position::new(self.position.line(), col.min(max_col));

        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;
    use crate::app::viewport::Viewport;

    fn buffer_with_lines(lines: &[&str]) -> Buffer {
        Buffer::new(lines.join("\n"))
    }

    fn set_cursor(cursor: &mut Cursor, line: usize, col: usize) {
        cursor.position = Position::new(line, col);
    }

    #[test]
    fn should_move_right_until_end_of_line() {
        let buffer = buffer_with_lines(&["abc"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position().col(), 2);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(cursor.position().col(), 3);

        cursor.handle_event(CursorEvent::MoveRight, &buffer);
        assert_eq!(
            cursor.position().col(),
            3,
            "Should not move past end of line"
        );
    }

    #[test]
    fn should_move_left_and_stop_at_start() {
        let buffer = buffer_with_lines(&["abc"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position().col(), 0);

        cursor.handle_event(CursorEvent::MoveLeft, &buffer);
        assert_eq!(cursor.position().col(), 0, "Should not go below column 0");
    }

    #[test]
    fn should_move_down_and_up_across_lines_and_clamp_column() {
        let buffer = buffer_with_lines(&["abc", "d", "efg"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::MoveDown, &buffer);
        assert_eq!(cursor.position().line(), 1);
        assert_eq!(
            cursor.position().col(),
            1,
            "Should clamp to line 1's max col"
        );

        cursor.handle_event(CursorEvent::MoveDown, &buffer);
        assert_eq!(cursor.position().line(), 2);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::MoveUp, &buffer);
        assert_eq!(cursor.position().line(), 1);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::MoveUp, &buffer);
        assert_eq!(cursor.position().line(), 0);
        assert_eq!(cursor.position().col(), 1);
    }

    #[test]
    fn should_move_to_line_start_and_end() {
        let buffer = buffer_with_lines(&["abcd"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::MoveToLineStart, &buffer);
        assert_eq!(cursor.position().col(), 0);

        cursor.handle_event(CursorEvent::MoveToLineEnd, &buffer);
        assert_eq!(cursor.position().col(), 4);
    }

    #[test]
    fn should_set_position_within_bounds_and_clamp_if_needed() {
        let buffer = buffer_with_lines(&["123", "4567"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::SetPosition { line: 5, col: 99 }, &buffer);
        assert_eq!(cursor.position().line(), 1);
        assert_eq!(cursor.position().col(), 4);
    }

    #[test]
    fn should_move_to_first_non_blank_on_caret() {
        let buffer = buffer_with_lines(&["  hello"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 5);

        cursor.handle_event(CursorEvent::MoveToFirstNonBlank, &buffer);

        assert_eq!(cursor.position().col(), 2);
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
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::MoveToLastLine, &buffer);

        assert_eq!(cursor.position().line(), 2);
        assert_eq!(cursor.position().col(), 2);
    }

    #[test]
    fn should_offset_screen_position_by_viewport_scroll() {
        use crate::ui::components::editor::Editor;

        let cursor = Cursor {
            position: Position::new(10, 20),
        };
        let viewport = Viewport {
            scroll_top: 5,
            scroll_left: 3,
        };
        let area = ratatui::layout::Rect::new(0, 0, 80, 24);
        let text_area = Editor::text_area(area, 100);
        let pos = render::calculate_cursor_position(&cursor, text_area, &viewport);

        assert_eq!(pos.x, text_area.x + 17);
        assert_eq!(pos.y, text_area.y + 5);
    }
}
