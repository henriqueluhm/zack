//! Editor component rendering logic.
//!
//! This module defines the `Editor` component, responsible for rendering the main text
//! editing area of the Zack text editor. It displays the contents of the buffer,
//! including the current mode and styling.

use crate::app::{App, buffer::Buffer, viewport::Viewport};
use crate::types::position::Position;
use crate::types::range::{Range, RangeKind};
use ratatui::{
    buffer::Buffer as RatatuiBuffer,
    layout::{Alignment, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

/// The `Editor` component responsible for rendering the editable text area.
pub struct Editor;

const HEADER_HEIGHT: u16 = 1;
const FOOTER_HEIGHT: u16 = 1;
const RULE_HEIGHT: u16 = 1;
const CHROME_INSET: &str = "  ";

/// Layout regions for the header, content (gutter + text), and footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditorLayout {
    pub header: Rect,
    pub header_rule: Rect,
    pub gutter: Rect,
    pub text: Rect,
    pub footer_rule: Rect,
    pub footer: Rect,
}

/// Width of the line-number gutter for the given buffer line count.
pub fn line_gutter_width(total_lines: usize) -> u16 {
    let digits = total_lines.max(1).ilog10() + 1;

    digits.max(3) as u16 + 1
}

/// Line index range `[start, end)` to render for the current viewport.
pub(crate) fn visible_line_range(
    scroll_top: usize,
    view_height: usize,
    total_lines: usize,
) -> (usize, usize) {
    let end = (scroll_top + view_height).min(total_lines);

    (scroll_top, end)
}

fn build_visible_text(buffer: &Buffer, scroll_top: usize, view_height: usize) -> String {
    let (start, end) = visible_line_range(scroll_top, view_height, buffer.len_lines());
    let mut text = String::new();

    for line in start..end {
        text.push_str(&buffer.line_text(line));
    }

    text
}

/// Formats the bottom-right status: `Ln X, Col Y. Z mb` (1-based line/col).
pub fn status_label(position: Position, size_bytes: usize) -> String {
    let mb = size_bytes as f64 / (1024.0 * 1024.0);

    format!(
        "Ln {}, Col {}. {:.2} mb",
        position.line() + 1,
        position.col() + 1,
        mb
    )
}

fn content_rect(area: Rect) -> Rect {
    let top = area.y + HEADER_HEIGHT + RULE_HEIGHT;
    let bottom = area.bottom().saturating_sub(FOOTER_HEIGHT + RULE_HEIGHT);
    let height = bottom.saturating_sub(top);

    Rect {
        x: area.x,
        y: top,
        width: area.width,
        height,
    }
}

impl Editor {
    /// Computes header, content, gutter, text, and footer rects.
    pub fn layout(area: Rect, total_lines: usize) -> EditorLayout {
        let header = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: HEADER_HEIGHT.min(area.height),
        };

        let header_rule = Rect {
            x: area.x,
            y: header.bottom().min(area.bottom()),
            width: area.width,
            height: if area.height > HEADER_HEIGHT {
                RULE_HEIGHT
            } else {
                0
            },
        };

        let footer = Rect {
            x: area.x,
            y: area.bottom().saturating_sub(FOOTER_HEIGHT),
            width: area.width,
            height: FOOTER_HEIGHT.min(area.height),
        };

        let footer_rule = Rect {
            x: area.x,
            y: footer.y.saturating_sub(RULE_HEIGHT),
            width: area.width,
            height: if area.height > HEADER_HEIGHT + FOOTER_HEIGHT + RULE_HEIGHT {
                RULE_HEIGHT
            } else {
                0
            },
        };

        let content = content_rect(area);
        let gutter_w = line_gutter_width(total_lines).min(content.width);

        let gutter = Rect {
            x: content.x,
            y: content.y,
            width: gutter_w,
            height: content.height,
        };

        let text = Rect {
            x: content.x.saturating_add(gutter_w),
            y: content.y,
            width: content.width.saturating_sub(gutter_w),
            height: content.height,
        };

        EditorLayout {
            header,
            header_rule,
            gutter,
            text,
            footer_rule,
            footer,
        }
    }

    /// Drawable text region (excludes gutter, header, and footer chrome).
    pub fn text_area(area: Rect, total_lines: usize) -> Rect {
        Self::layout(area, total_lines).text
    }

    /// Renders the editor component onto the provided area of the screen.
    pub fn render(app: &App, area: Rect, buf: &mut RatatuiBuffer) {
        let title = app.file().title_label();
        let mode_label = app.mode().get_mode_label();
        let total_lines = app.buffer().len_lines();
        let layout = Self::layout(area, total_lines);

        let scroll_top = app.viewport().scroll_top;
        let scroll_left = app.viewport().scroll_left.min(u16::MAX as usize) as u16;
        let view_height = layout.text.height as usize;
        let text = build_visible_text(app.buffer(), scroll_top, view_height);

        render_header(layout.header, &title, buf);
        render_horizontal_rule(layout.header_rule, buf);
        render_line_gutter(layout.gutter, scroll_top, view_height, total_lines, buf);

        Paragraph::new(text)
            .scroll((0, scroll_left))
            .fg(Color::Gray)
            .bg(Color::Reset)
            .alignment(Alignment::Left)
            .render(layout.text, buf);
        if let Some(selection) = app.mode().selection(app.cursor_position()) {
            render_selection(app.buffer(), &selection, layout.text, app.viewport(), buf);
        }

        render_horizontal_rule(layout.footer_rule, buf);
        render_footer(
            layout.footer,
            mode_label,
            app.cursor_position(),
            app.buffer().len_bytes(),
            buf,
        );
    }
}

/// Highlights the selected cells. Empty lines inside the selection still get one
/// highlighted cell so the selection reads as continuous.
fn render_selection(
    buffer: &Buffer,
    selection: &Range,
    text_area: Rect,
    viewport: &Viewport,
    buf: &mut RatatuiBuffer,
) {
    let style = Style::default().bg(Color::DarkGray).fg(Color::White);
    let first_visible = viewport.scroll_top;
    let last_visible = first_visible + text_area.height as usize;
    let last_line = selection
        .end()
        .line()
        .min(buffer.len_lines().saturating_sub(1));

    for line in
        selection.start().line().max(first_visible)..=last_line.min(last_visible.saturating_sub(1))
    {
        let line_len = buffer.max_visible_col(&Position::new(line, 0));
        let (from, to) = match selection.kind() {
            RangeKind::Linewise => (0, line_len.max(1)),
            RangeKind::Charwise => {
                let from = if line == selection.start().line() {
                    selection.start().col()
                } else {
                    0
                };
                let to = if line == selection.end().line() {
                    selection.end().col()
                } else {
                    line_len + 1
                };

                (from, to.min(line_len.max(from + 1)))
            }
        };
        let y = text_area.y + (line - first_visible) as u16;

        for col in from.max(viewport.scroll_left)..to {
            let x = text_area.x as usize + col - viewport.scroll_left;

            if x >= text_area.right() as usize {
                break;
            }

            if let Some(cell) = buf.cell_mut((x as u16, y)) {
                cell.set_style(style);
            }
        }
    }
}

fn chrome_style() -> Style {
    Style::default().fg(Color::DarkGray)
}

fn render_header(area: Rect, title: &str, buf: &mut RatatuiBuffer) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    Paragraph::new(Line::from(Span::styled(
        format!("{CHROME_INSET}{title}"),
        chrome_style(),
    )))
    .render(area, buf);
}

fn render_horizontal_rule(area: Rect, buf: &mut RatatuiBuffer) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let style = chrome_style();
    for x in area.x..area.right() {
        buf[(x, area.y)].set_char('─').set_style(style);
    }
}

fn render_line_gutter(
    gutter: Rect,
    scroll_top: usize,
    view_height: usize,
    total_lines: usize,
    buf: &mut RatatuiBuffer,
) {
    if gutter.width == 0 || gutter.height == 0 {
        return;
    }

    let (start, end) = visible_line_range(scroll_top, view_height, total_lines);
    let num_width = gutter.width.saturating_sub(1) as usize;
    let style = Style::default().fg(Color::DarkGray);

    for (row, line_idx) in (start..end).enumerate() {
        let y = gutter.y + row as u16;
        if y >= gutter.bottom() {
            break;
        }

        let label = format!("{:>num_width$}", line_idx + 1);
        for (col, ch) in label.chars().enumerate() {
            let x = gutter.x + col as u16;
            if x < gutter.right() {
                buf[(x, y)].set_char(ch).set_style(style);
            }
        }
    }
}

fn render_footer(
    area: Rect,
    mode_label: &str,
    position: Position,
    size_bytes: usize,
    buf: &mut RatatuiBuffer,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let status = status_label(position, size_bytes);
    let mode = format!("{CHROME_INSET}{mode_label}");
    let mode_len = mode.chars().count() as u16;
    let status_len = status.chars().count() as u16;
    let style = chrome_style();

    for col in 0..area.width {
        let x = area.x + col;
        buf[(x, area.y)].set_char(' ').set_style(style);
    }

    for (col, ch) in mode.chars().enumerate() {
        let x = area.x + col as u16;
        if x < area.right() {
            buf[(x, area.y)].set_char(ch).set_style(style);
        }
    }

    if status_len <= area.width {
        let status_x = area.x + area.width.saturating_sub(status_len);
        for (col, ch) in status.chars().enumerate() {
            let x = status_x + col as u16;
            if x >= area.x + mode_len && x < area.right() {
                buf[(x, area.y)].set_char(ch).set_style(style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;
    use ratatui::layout::Rect;

    #[test]
    fn should_reserve_header_footer_and_rules_outside_text_area() {
        let area = Rect::new(0, 0, 20, 10);
        let layout = Editor::layout(area, 1);

        assert_eq!(layout.header, Rect::new(0, 0, 20, 1));
        assert_eq!(layout.header_rule, Rect::new(0, 1, 20, 1));
        assert_eq!(layout.footer, Rect::new(0, 9, 20, 1));
        assert_eq!(layout.footer_rule, Rect::new(0, 8, 20, 1));
        assert_eq!(layout.text, Rect::new(4, 2, 16, 6));
    }

    #[test]
    fn should_reserve_gutter_width_based_on_line_count() {
        assert_eq!(line_gutter_width(1), 4);
        assert_eq!(line_gutter_width(999), 4);
        assert_eq!(line_gutter_width(1000), 5);
    }

    #[test]
    fn should_shrink_text_area_by_gutter_width() {
        let area = Rect::new(0, 0, 40, 12);
        let layout = Editor::layout(area, 100);

        assert_eq!(layout.gutter.width, 4);
        assert_eq!(layout.text.x, layout.gutter.x + 4);
        assert_eq!(layout.text.width, area.width - 4);
    }

    #[test]
    fn should_format_status_with_one_based_line_and_col() {
        let label = status_label(Position::new(0, 0), 512 * 1024);
        assert_eq!(label, "Ln 1, Col 1. 0.50 mb");
    }

    #[test]
    fn should_return_zero_width_range_for_empty_buffer() {
        assert_eq!(visible_line_range(0, 10, 0), (0, 0));
    }

    #[test]
    fn should_clamp_visible_range_at_file_end_for_g_motion() {
        assert_eq!(visible_line_range(995, 20, 1000), (995, 1000));
    }

    #[test]
    fn should_start_at_top_for_gg_motion() {
        assert_eq!(visible_line_range(0, 20, 1000), (0, 20));
    }

    #[test]
    fn should_match_legacy_line_skip_for_visible_text() {
        let buffer = Buffer::new("a\nb\nc\nd\ne\n".to_string());
        let scroll_top = 2;
        let view_height = 2;

        let visible = build_visible_text(&buffer, scroll_top, view_height);

        let mut legacy = String::new();
        for (idx, line) in buffer.lines().enumerate() {
            if (scroll_top..scroll_top + view_height).contains(&idx) {
                legacy.push_str(&line.to_string());
            }
        }

        assert_eq!(visible, legacy);
        assert_eq!(visible, "c\nd\n");
    }
}
