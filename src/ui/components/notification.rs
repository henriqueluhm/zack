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

        let max_width = ((area.width as f32) * 0.4).ceil() as u16;
        let max_width = max_width.clamp(20, area.width.saturating_sub(2));
        let toast_height = 3u16;

        for (index, notification) in visible.iter().enumerate() {
            let bottom_index = visible.len() - 1 - index;
            let y = area
                .height
                .saturating_sub(2)
                .saturating_sub((bottom_index as u16 + 1) * toast_height);

            if y == 0 && bottom_index > 0 {
                break;
            }

            let toast_area = Rect {
                x: area.width.saturating_sub(max_width + 1),
                y,
                width: max_width,
                height: toast_height,
            };

            render_toast(*notification, toast_area, buf, max_width as usize);
        }
    }

    pub fn render_history_modal(
        &self,
        state: &NotificationState,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let modal_width = area.width.saturating_sub(4).clamp(30, area.width);
        let modal_height = area.height.saturating_sub(4).clamp(8, area.height);
        let modal_area = Rect {
            x: (area.width - modal_width) / 2,
            y: (area.height - modal_height) / 2,
            width: modal_width,
            height: modal_height,
        };

        Clear.render(modal_area, buf);

        let inner_height = modal_height.saturating_sub(2) as usize;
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

        let title = format!(
            " Notifications ({}) — j/k scroll, Esc close ",
            history.len()
        );

        Paragraph::new(body)
            .block(
                Block::default()
                    .border_type(BorderType::Rounded)
                    .title(title)
                    .title_alignment(Alignment::Center),
            )
            .wrap(Wrap { trim: false })
            .render(modal_area, buf);
    }
}

fn render_toast(notification: &Notification, area: Rect, buf: &mut Buffer, max_width: usize) {
    let message = truncate_message(&notification.message, max_width.saturating_sub(6));
    let text = format!("[{}] {}", notification.level.label(), message);
    let color = level_color(notification.level);

    Paragraph::new(text)
        .block(
            Block::default()
                .border_type(BorderType::Plain)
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
}
