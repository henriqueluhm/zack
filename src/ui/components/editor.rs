//! Editor component rendering logic.
//!
//! This module defines the `Editor` component, responsible for rendering the main text
//! editing area of the Zack text editor. It displays the contents of the buffer,
//! including the current mode and styling.

use crate::app::App;
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Rect},
    style::{Color, Stylize},
    widgets::{Block, BorderType, Paragraph, Widget},
};

/// The `Editor` component responsible for rendering the editable text area.
pub struct Editor;

/// Extra horizontal space between block titles and the rounded border on both sides.
const TITLE_BORDER_INSET: &str = "  ";

fn editor_block(title: &str, mode_label: &str) -> Block<'static> {
    Block::bordered()
        .title(format!("{TITLE_BORDER_INSET}{title}{TITLE_BORDER_INSET}"))
        .title_alignment(Alignment::Left)
        .title_bottom(format!(
            "{TITLE_BORDER_INSET}{mode_label}{TITLE_BORDER_INSET}"
        ))
        .title_alignment(Alignment::Left)
        .border_type(BorderType::Rounded)
}

impl Editor {
    /// Inner drawable region inside the editor block (borders + mode label excluded).
    pub fn content_area(area: Rect, title: &str, mode_label: &str) -> Rect {
        editor_block(title, mode_label).inner(area)
    }

    /// Renders the editor component onto the provided area of the screen.
    pub fn render(app: &App, area: Rect, buf: &mut Buffer) {
        let title = app.file().title_label();
        let mode_label = app.mode().get_mode_label();
        let block = editor_block(&title, mode_label);

        let mut text = String::new();
        for line in app.buffer().lines() {
            text.push_str(&line.to_string());
        }

        let scroll_top = app.viewport().scroll_top.min(u16::MAX as usize) as u16;
        let scroll_left = app.viewport().scroll_left.min(u16::MAX as usize) as u16;

        Paragraph::new(text)
            .block(block)
            .scroll((scroll_top, scroll_left))
            .fg(Color::Gray)
            .bg(Color::Reset)
            .alignment(Alignment::Left)
            .render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn should_exclude_borders_and_mode_label_from_content_area() {
        let area = Rect::new(0, 0, 20, 10);
        let inner = Editor::content_area(area, "test.txt", "normal");

        assert_eq!(inner.x, 1);
        assert_eq!(inner.y, 1);
        assert_eq!(inner.width, 18);
        assert_eq!(inner.height, 8);
    }
}
