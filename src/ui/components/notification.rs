//! Notification UI: bottom-right toast stack and scrollable history modal.

use crate::app::notification::{Notification, NotificationLevel, NotificationState};
use crate::event::AppEvent;
use crate::ui::components::FocusableComponent;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Widget, Wrap},
};

const TOAST_HEIGHT: u16 = 3;

fn level_color(level: NotificationLevel) -> Color {
    match level {
        NotificationLevel::Error => Color::Red,
        NotificationLevel::Warn => Color::Yellow,
        NotificationLevel::Info => Color::Cyan,
        NotificationLevel::Success => Color::Green,
    }
}

fn truncate_message(message: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if message.chars().count() <= max_width {
        return message.to_string();
    }
    if max_width <= 1 {
        return "…".to_string();
    }
    let take = max_width - 1;
    format!("{}…", message.chars().take(take).collect::<String>())
}

/// Width fraction for toast stack: wider on small terminals so text stays readable.
fn toast_width_fraction(area_width: u16) -> f32 {
    if area_width < 30 {
        0.95
    } else if area_width < 60 {
        0.65
    } else {
        0.4
    }
}

/// Computes toast width in columns, always within the drawable area.
fn toast_max_width(area_width: u16) -> u16 {
    if area_width <= 2 {
        return 0;
    }

    let available = area_width.saturating_sub(2);
    let desired = ((area_width as f32) * toast_width_fraction(area_width)).ceil() as u16;

    desired.clamp(8.min(available), available)
}

/// Centers a modal that fills most of the screen, with tighter margins on small terminals.
fn history_modal_rect(area: Rect) -> Rect {
    let margin = if area.width < 40 || area.height < 15 {
        1
    } else {
        2
    };

    let modal_width = area.width.saturating_sub(margin * 2).max(1);
    let modal_height = area.height.saturating_sub(margin * 2).max(3);
    
    Rect {
        x: area.x + (area.width.saturating_sub(modal_width)) / 2,
        y: area.y + (area.height.saturating_sub(modal_height)) / 2,
        width: modal_width,
        height: modal_height,
    }
}

fn history_modal_title(area_width: u16, count: usize) -> String {
    if area_width < 44 {
        format!(" Notifications ({count}) ")
    } else {
        format!(" Notifications ({count}) — j/k scroll, Esc close ")
    }
}

#[derive(Debug, Default)]
pub struct NotificationHistory {
    pub scroll_offset: usize,
}

impl NotificationHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_scroll(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn handle_key(&mut self, key: KeyEvent, history_len: usize) -> Vec<AppEvent> {
        match key.code {
            KeyCode::Esc => vec![
                AppEvent::Notification(crate::app::notification::NotificationEvent::CloseHistory),
                AppEvent::ChangeFocus(FocusableComponent::Editor),
            ],
            KeyCode::Char('j') => {
                if self.scroll_offset + 1 < history_len {
                    self.scroll_offset += 1;
                }
                vec![]
            }
            KeyCode::Char('k') => {
                self.scroll_offset = self.scroll_offset.saturating_sub(1);
                vec![]
            }
            _ => vec![],
        }
    }

    pub fn render_toasts(
        state: &NotificationState,
        area: Rect,
        buf: &mut Buffer,
        hide_when_modal_open: bool,
    ) {
        if hide_when_modal_open {
            return;
        }

        let visible = state.visible_notifications();
        if visible.is_empty() {
            return;
        }

        let max_width = toast_max_width(area.width);
        if max_width == 0 {
            return;
        }

        for (index, notification) in visible.iter().enumerate() {
            let bottom_index = visible.len() - 1 - index;
            let y = area
                .height
                .saturating_sub(1)
                .saturating_sub((bottom_index as u16 + 1) * TOAST_HEIGHT);

            if y == 0 && bottom_index > 0 {
                break;
            }

            let toast_area = Rect {
                x: area.width.saturating_sub(max_width + 1),
                y,
                width: max_width,
                height: TOAST_HEIGHT,
            };

            render_toast(notification, toast_area, buf, max_width as usize);
        }
    }

    pub fn render_history_modal(&self, state: &NotificationState, area: Rect, buf: &mut Buffer) {
        let modal_area = history_modal_rect(area);

        Clear.render(modal_area, buf);

        let inner_height = modal_area.height.saturating_sub(2) as usize;
        let history = state.history();
        let visible_lines: Vec<Line> = history
            .iter()
            .rev()
            .skip(self.scroll_offset)
            .take(inner_height)
            .map(notification_line)
            .collect();

        let body = if visible_lines.is_empty() {
            vec![Line::from(Span::styled(
                "No notifications this session.",
                Style::default().fg(Color::DarkGray),
            ))]
        } else {
            visible_lines
        };

        let title = history_modal_title(modal_area.width, history.len());

        Paragraph::new(body)
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(title)
                    .title_alignment(Alignment::Center),
            )
            .wrap(Wrap { trim: false })
            .render(modal_area, buf);
    }
}

fn render_toast(notification: &Notification, area: Rect, buf: &mut Buffer, max_width: usize) {
    let label_len = notification.level.label().len() + 3; // "[XX] "
    let message = truncate_message(
        &notification.message,
        max_width.saturating_sub(2).saturating_sub(label_len),
    );
    let text = format!("[{}] {}", notification.level.label(), message);
    let color = level_color(notification.level);

    Paragraph::new(text)
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(color))
                .style(Style::default().fg(color)),
        )
        .style(Style::default().fg(color).add_modifier(Modifier::BOLD))
        .render(area, buf);
}

fn notification_line(notification: &Notification) -> Line<'static> {
    let color = level_color(notification.level);
    Line::from(vec![
        Span::styled(
            format!("[{}] ", notification.level.label()),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(notification.message.clone()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn should_close_history_on_esc() {
        let mut history = NotificationHistory::new();
        let events = history.handle_key(key(KeyCode::Esc), 3);

        assert!(events.iter().any(|e| matches!(
            e,
            AppEvent::Notification(crate::app::notification::NotificationEvent::CloseHistory)
        )));
        assert!(events.contains(&AppEvent::ChangeFocus(FocusableComponent::Editor)));
    }

    #[test]
    fn should_scroll_history_with_j_and_k() {
        let mut history = NotificationHistory::new();

        history.handle_key(key(KeyCode::Char('j')), 5);
        assert_eq!(history.scroll_offset, 1);

        history.handle_key(key(KeyCode::Char('k')), 5);
        assert_eq!(history.scroll_offset, 0);
    }

    #[test]
    fn should_use_nearly_full_width_on_small_terminals_for_toasts() {
        assert_eq!(toast_max_width(20), 18);
        assert_eq!(toast_max_width(24), 22);
    }

    #[test]
    fn should_use_fraction_width_on_large_terminals_for_toasts() {
        assert_eq!(toast_max_width(120), 48);
    }

    #[test]
    fn should_return_zero_toast_width_when_area_too_narrow() {
        assert_eq!(toast_max_width(2), 0);
        assert_eq!(toast_max_width(0), 0);
    }

    #[test]
    fn should_fit_history_modal_on_small_terminals() {
        let area = Rect::new(0, 0, 25, 10);
        let modal = history_modal_rect(area);

        assert_eq!(modal.width, 23);
        assert_eq!(modal.height, 8);
        assert_eq!(modal.x, 1);
        assert_eq!(modal.y, 1);
    }

    #[test]
    fn should_use_tight_margins_on_small_terminals_for_history_modal() {
        let area = Rect::new(0, 0, 30, 12);
        let modal = history_modal_rect(area);

        assert_eq!(modal.width, 28);
        assert_eq!(modal.height, 10);
    }

    #[test]
    fn should_use_short_title_on_narrow_history_modal() {
        assert_eq!(history_modal_title(30, 3), " Notifications (3) ");
    }

    #[test]
    fn should_use_full_title_on_wide_history_modal() {
        assert_eq!(
            history_modal_title(80, 5),
            " Notifications (5) — j/k scroll, Esc close "
        );
    }

    #[test]
    fn should_center_history_modal_on_large_terminals() {
        let area = Rect::new(0, 0, 80, 24);
        let modal = history_modal_rect(area);

        assert_eq!(modal.width, 76);
        assert_eq!(modal.height, 20);
        assert_eq!(modal.x, 2);
        assert_eq!(modal.y, 2);
    }
}
