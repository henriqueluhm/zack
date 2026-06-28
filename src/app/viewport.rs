//! Editor viewport: vertical and horizontal scroll offsets.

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

        if cursor.line < self.scroll_top {
            self.scroll_top = cursor.line;
        } else if cursor.line >= self.scroll_top + view_height {
            self.scroll_top = cursor.line + 1 - view_height;
        }

        if cursor.col < self.scroll_left {
            self.scroll_left = cursor.col;
        } else if cursor.col >= self.scroll_left + view_width {
            self.scroll_left = cursor.col + 1 - view_width;
        }
    }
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
    fn should_not_scroll_when_view_has_zero_size() {
        let mut viewport = Viewport {
            scroll_top: 3,
            scroll_left: 4,
        };

        viewport.ensure_cursor_visible(&pos(10, 20), 0, 0);

        assert_eq!(viewport.scroll_top, 3);
        assert_eq!(viewport.scroll_left, 4);
    }
}
