//! Editor viewport: vertical and horizontal scroll offsets.

use crate::app::buffer::Buffer;
use crate::app::cursor::Cursor;
use crate::types::position::Position;

/// Tracks the top-left visible cell of the editor content area.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub scroll_top: usize,
    pub scroll_left: usize,
}

impl Viewport {
    /// Keeps the cursor on screen by adjusting scroll offsets (nvim-style edge scroll).
    pub fn ensure_cursor_visible(
        &mut self,
        cursor: &Position,
        view_width: usize,
        view_height: usize,
    ) {
        if view_width == 0 || view_height == 0 {
            return;
        }

        if cursor.line() < self.scroll_top {
            self.scroll_top = cursor.line();
        } else if cursor.line() >= self.scroll_top + view_height {
            self.scroll_top = cursor.line() + 1 - view_height;
        }

        if cursor.col() < self.scroll_left {
            self.scroll_left = cursor.col();
        } else if cursor.col() >= self.scroll_left + view_width {
            self.scroll_left = cursor.col() + 1 - view_width;
        }
    }

    /// Places `line` on the vertical center row when possible, clamped at file edges.
    pub fn center_on_line(&mut self, line: usize, view_height: usize, total_lines: usize) {
        if view_height == 0 {
            return;
        }

        let center_row = view_height / 2;
        let max_top = max_scroll_top(view_height, total_lines);
        self.scroll_top = line.saturating_sub(center_row).min(max_top);
    }

    /// Places `line` on the top visible row when possible, clamped at file edges.
    pub fn scroll_line_to_top(&mut self, line: usize, view_height: usize, total_lines: usize) {
        if view_height == 0 {
            return;
        }

        let max_top = max_scroll_top(view_height, total_lines);
        self.scroll_top = line.min(max_top);
    }

    /// Places `line` on the bottom visible row when possible, clamped at file edges.
    pub fn scroll_line_to_bottom(&mut self, line: usize, view_height: usize, total_lines: usize) {
        if view_height == 0 {
            return;
        }

        let max_top = max_scroll_top(view_height, total_lines);
        self.scroll_top = line
            .saturating_add(1)
            .saturating_sub(view_height)
            .min(max_top);
    }

    /// Half-page scroll down: moves the cursor down and centers the viewport on it.
    pub fn half_page_down(&mut self, cursor: &mut Cursor, buffer: &Buffer, view_height: usize) {
        let lines = view_height.max(1) / 2;
        let total = buffer.len_lines();
        cursor.move_line_by(lines as i32, buffer);
        self.center_on_line(cursor.position().line(), view_height, total);
    }

    /// Half-page scroll up: moves the cursor up and centers the viewport on it.
    pub fn half_page_up(&mut self, cursor: &mut Cursor, buffer: &Buffer, view_height: usize) {
        let lines = view_height.max(1) / 2;
        let total = buffer.len_lines();
        cursor.move_line_by(-(lines as i32), buffer);
        self.center_on_line(cursor.position().line(), view_height, total);
    }

    /// Centers the viewport on the cursor's current line.
    pub fn scroll_cursor_line_center(
        &mut self,
        cursor: &Cursor,
        buffer: &Buffer,
        view_height: usize,
    ) {
        let line = cursor.position().line();
        let total = buffer.len_lines();
        self.center_on_line(line, view_height, total);
    }

    /// Places the cursor's line at the top of the viewport.
    pub fn scroll_cursor_line_top(&mut self, cursor: &Cursor, buffer: &Buffer, view_height: usize) {
        let line = cursor.position().line();
        let total = buffer.len_lines();
        self.scroll_line_to_top(line, view_height, total);
    }

    /// Places the cursor's line at the bottom of the viewport.
    pub fn scroll_cursor_line_bottom(
        &mut self,
        cursor: &Cursor,
        buffer: &Buffer,
        view_height: usize,
    ) {
        let line = cursor.position().line();
        let total = buffer.len_lines();
        self.scroll_line_to_bottom(line, view_height, total);
    }
}

fn max_scroll_top(view_height: usize, total_lines: usize) -> usize {
    total_lines.saturating_sub(view_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(line: usize, col: usize) -> Position {
        Position::new(line, col)
    }

    #[test]
    fn should_scroll_down_when_cursor_moves_below_visible_area() {
        let mut viewport = Viewport {
            scroll_top: 0,
            scroll_left: 0,
        };

        viewport.ensure_cursor_visible(&pos(10, 0), 80, 5);

        assert_eq!(viewport.scroll_top, 6);
    }

    #[test]
    fn should_scroll_up_when_cursor_moves_above_visible_area() {
        let mut viewport = Viewport {
            scroll_top: 10,
            scroll_left: 0,
        };

        viewport.ensure_cursor_visible(&pos(5, 0), 80, 5);

        assert_eq!(viewport.scroll_top, 5);
    }

    #[test]
    fn should_not_scroll_when_cursor_stays_in_view() {
        let mut viewport = Viewport {
            scroll_top: 2,
            scroll_left: 4,
        };

        viewport.ensure_cursor_visible(&pos(4, 10), 80, 10);

        assert_eq!(viewport.scroll_top, 2);
        assert_eq!(viewport.scroll_left, 4);
    }

    #[test]
    fn should_scroll_right_when_cursor_moves_past_visible_width() {
        let mut viewport = Viewport {
            scroll_top: 0,
            scroll_left: 0,
        };

        viewport.ensure_cursor_visible(&pos(0, 100), 40, 10);

        assert_eq!(viewport.scroll_left, 61);
    }

    #[test]
    fn should_scroll_left_when_cursor_moves_before_visible_width() {
        let mut viewport = Viewport {
            scroll_top: 0,
            scroll_left: 50,
        };

        viewport.ensure_cursor_visible(&pos(0, 10), 40, 10);

        assert_eq!(viewport.scroll_left, 10);
    }

    #[test]
    fn should_center_line_in_viewport_when_room_allows() {
        let mut viewport = Viewport::default();

        viewport.center_on_line(50, 20, 100);

        assert_eq!(viewport.scroll_top, 40);
    }

    #[test]
    fn should_clamp_center_at_top_of_file() {
        let mut viewport = Viewport::default();

        viewport.center_on_line(3, 20, 100);

        assert_eq!(viewport.scroll_top, 0);
    }

    #[test]
    fn should_clamp_center_at_bottom_of_file() {
        let mut viewport = Viewport::default();

        viewport.center_on_line(99, 20, 100);

        assert_eq!(viewport.scroll_top, 80);
    }

    #[test]
    fn should_place_line_at_top_of_viewport_on_scroll_line_to_top() {
        let mut viewport = Viewport::default();

        viewport.scroll_line_to_top(25, 20, 100);

        assert_eq!(viewport.scroll_top, 25);
    }

    #[test]
    fn should_clamp_scroll_line_to_top_at_bottom_of_file() {
        let mut viewport = Viewport::default();

        viewport.scroll_line_to_top(95, 20, 100);

        assert_eq!(viewport.scroll_top, 80);
    }

    #[test]
    fn should_place_line_at_bottom_of_viewport_on_scroll_line_to_bottom() {
        let mut viewport = Viewport::default();

        viewport.scroll_line_to_bottom(50, 20, 100);

        assert_eq!(viewport.scroll_top, 31);
    }

    #[test]
    fn should_clamp_scroll_line_to_bottom_at_top_of_file() {
        let mut viewport = Viewport::default();

        viewport.scroll_line_to_bottom(3, 20, 100);

        assert_eq!(viewport.scroll_top, 0);
    }

    #[test]
    fn should_not_scroll_when_view_has_zero_size() {
        let mut viewport = Viewport {
            scroll_top: 3,
            scroll_left: 4,
        };

        viewport.ensure_cursor_visible(&pos(10, 20), 0, 0);

        assert_eq!(viewport.scroll_top, 3);
        assert_eq!(viewport.scroll_left, 4);
    }

    fn buffer_with_lines(count: usize) -> Buffer {
        let text = (0..count)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        Buffer::new(text)
    }

    #[test]
    fn should_scroll_viewport_and_cursor_on_half_page_down() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 5, col: 0 },
            &buffer,
        );

        viewport.half_page_down(&mut cursor, &buffer, 20);

        assert_eq!(viewport.scroll_top, 5);
        assert_eq!(cursor.position(), Position::new(15, 0));
    }

    #[test]
    fn should_keep_cursor_on_center_row_after_half_page_down_when_possible() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 50, col: 0 },
            &buffer,
        );

        viewport.half_page_down(&mut cursor, &buffer, 20);

        let center_row = 20 / 2;
        assert_eq!(
            cursor.position().line().saturating_sub(viewport.scroll_top),
            center_row
        );
    }

    #[test]
    fn should_scroll_viewport_and_cursor_on_half_page_up() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 5, col: 0 },
            &buffer,
        );

        viewport.half_page_down(&mut cursor, &buffer, 20);
        viewport.half_page_up(&mut cursor, &buffer, 20);

        assert_eq!(viewport.scroll_top, 0);
        assert_eq!(cursor.position(), Position::new(5, 0));
    }

    #[test]
    fn should_center_viewport_on_cursor_line_with_zz() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 50, col: 0 },
            &buffer,
        );

        viewport.scroll_cursor_line_center(&cursor, &buffer, 20);

        assert_eq!(viewport.scroll_top, 40);
        assert_eq!(cursor.position(), Position::new(50, 0));
    }

    #[test]
    fn should_place_cursor_line_at_top_of_viewport_with_zt() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 50, col: 0 },
            &buffer,
        );

        viewport.scroll_cursor_line_top(&cursor, &buffer, 20);

        assert_eq!(viewport.scroll_top, 50);
        assert_eq!(cursor.position(), Position::new(50, 0));
    }

    #[test]
    fn should_place_cursor_line_at_bottom_of_viewport_with_zb() {
        let buffer = buffer_with_lines(100);
        let mut viewport = Viewport::default();
        let mut cursor = Cursor::new();
        cursor.handle_event(
            crate::app::cursor::CursorEvent::SetPosition { line: 50, col: 0 },
            &buffer,
        );

        viewport.scroll_cursor_line_bottom(&cursor, &buffer, 20);

        assert_eq!(viewport.scroll_top, 31);
        assert_eq!(cursor.position(), Position::new(50, 0));
    }
}
