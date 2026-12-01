//! Cursor management module for the Zack text editor.
//!
//! This module provides the [`Cursor`] struct which holds the current position
//! within the text buffer and methods to move or set the cursor position based
//! on various user actions. It also defines [`CursorEvent`], which represents
//! all possible cursor-related actions.

mod motion;
pub(crate) mod motions;
mod render;

pub use motion::{Motion, MotionKind};

use crate::app::{buffer::Buffer, modes::EditorMode, viewport::Viewport};
use crate::event::AppEvent;
use crate::types::position::Position;
use ratatui::Frame;

/// Represents the text cursor, tracking its current line and column position.
#[derive(Debug)]
pub struct Cursor {
    position: Position,
}

/// Events that can trigger cursor movement or repositioning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CursorEvent {
    /// Move the cursor with a [`Motion`]; a motion that cannot move is a no-op.
    Move(Motion),
    HalfPageDown,
    HalfPageUp,
    ScrollLineCenter,
    ScrollLineTop,
    ScrollLineBottom,
    SetPosition {
        line: usize,
        col: usize,
    },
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
            CursorEvent::Move(motion) => {
                if let Some(target) = motion.target(self.position, buffer) {
                    self.position = target;
                }
            }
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

        cursor.handle_event(CursorEvent::Move(Motion::Right), &buffer);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::Move(Motion::Right), &buffer);
        assert_eq!(cursor.position().col(), 2);

        cursor.handle_event(CursorEvent::Move(Motion::Right), &buffer);
        assert_eq!(cursor.position().col(), 3);

        cursor.handle_event(CursorEvent::Move(Motion::Right), &buffer);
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

        cursor.handle_event(CursorEvent::Move(Motion::Left), &buffer);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::Move(Motion::Left), &buffer);
        assert_eq!(cursor.position().col(), 0);

        cursor.handle_event(CursorEvent::Move(Motion::Left), &buffer);
        assert_eq!(cursor.position().col(), 0, "Should not go below column 0");
    }

    #[test]
    fn should_move_down_and_up_across_lines_and_clamp_column() {
        let buffer = buffer_with_lines(&["abc", "d", "efg"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::Move(Motion::Down), &buffer);
        assert_eq!(cursor.position().line(), 1);
        assert_eq!(
            cursor.position().col(),
            1,
            "Should clamp to line 1's max col"
        );

        cursor.handle_event(CursorEvent::Move(Motion::Down), &buffer);
        assert_eq!(cursor.position().line(), 2);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::Move(Motion::Up), &buffer);
        assert_eq!(cursor.position().line(), 1);
        assert_eq!(cursor.position().col(), 1);

        cursor.handle_event(CursorEvent::Move(Motion::Up), &buffer);
        assert_eq!(cursor.position().line(), 0);
        assert_eq!(cursor.position().col(), 1);
    }

    #[test]
    fn should_move_to_line_start_and_end() {
        let buffer = buffer_with_lines(&["abcd"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::Move(Motion::LineStart), &buffer);
        assert_eq!(cursor.position().col(), 0);

        cursor.handle_event(CursorEvent::Move(Motion::LineEnd), &buffer);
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

        cursor.handle_event(CursorEvent::Move(Motion::FirstNonBlank), &buffer);

        assert_eq!(cursor.position().col(), 2);
    }

    #[test]
    fn should_move_to_first_line_on_gg_event() {
        let buffer = buffer_with_lines(&["a", "b", "c"]);
        let mut cursor = Cursor::new();
        cursor.position = Position::new(2, 1);

        cursor.handle_event(CursorEvent::Move(Motion::FirstLine), &buffer);

        assert_eq!(cursor.position, Position::new(0, 0));
    }

    #[test]
    fn should_move_to_last_line_preserving_column_when_possible() {
        let buffer = buffer_with_lines(&["abc", "d", "efg"]);
        let mut cursor = Cursor::new();
        set_cursor(&mut cursor, 0, 2);

        cursor.handle_event(CursorEvent::Move(Motion::LastLine), &buffer);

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
