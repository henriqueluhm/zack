use super::Cursor;
use crate::app::{modes::EditorMode, viewport::Viewport};
use crossterm::{
    QueueableCommand,
    cursor::{self, SetCursorStyle},
};
use ratatui::{Frame, layout::Rect};
use std::io::{Write, stdout};

pub(crate) fn render_cursor(
    cursor: &Cursor,
    frame: &mut Frame,
    current_mode: EditorMode,
    text_area: Rect,
    viewport: &Viewport,
) -> std::io::Result<()> {
    let cursor_position = calculate_cursor_position(cursor, text_area, viewport);

    let mut stdout = stdout();
    frame.set_cursor_position(cursor_position);
    stdout.queue(set_cursor_style(current_mode))?;
    stdout.flush()
}

fn set_cursor_style(current_mode: EditorMode) -> SetCursorStyle {
    match current_mode {
        EditorMode::Insert => cursor::SetCursorStyle::SteadyBar,
        _ => cursor::SetCursorStyle::SteadyBlock,
    }
}

pub(crate) fn calculate_cursor_position(
    cursor: &Cursor,
    text_area: Rect,
    viewport: &Viewport,
) -> ratatui::layout::Position {
    let screen_line = cursor.position().line().saturating_sub(viewport.scroll_top);
    let screen_col = cursor.position().col().saturating_sub(viewport.scroll_left);

    ratatui::layout::Position {
        x: text_area.x + screen_col as u16,
        y: text_area.y + screen_line as u16,
    }
}
