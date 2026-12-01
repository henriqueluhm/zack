//! Quit confirmation dialog.
//!
//! Centered modal shown when the user tries to quit with unsaved changes.
//! Offers to save and quit, discard changes and quit, or cancel.

use crate::event::AppEvent;
use crate::ui::components::FocusableComponent;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Widget},
};

const DIALOG_HEIGHT: u16 = 5;
const DIALOG_MAX_WIDTH: u16 = 46;

#[derive(Debug, Default)]
pub struct QuitConfirm;

/// Centers a small modal, shrinking it on narrow terminals.
fn quit_confirm_rect(area: Rect) -> Rect {
    let width = DIALOG_MAX_WIDTH.min(area.width.saturating_sub(2)).max(1);
    let height = DIALOG_HEIGHT.min(area.height);

    Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

impl QuitConfirm {
    pub fn new() -> Self {
        Self
    }

    /// Handles a key event while the dialog is focused.
    ///
    /// - `s` / `y` / `Enter`: save, then quit if the save succeeds.
    /// - `d` / `n`: discard changes and quit.
    /// - `c` / `Esc`: cancel and return to the editor.
    pub fn handle_key(&self, key: KeyEvent) -> Vec<AppEvent> {
        match key.code {
            KeyCode::Char('s' | 'S' | 'y' | 'Y') | KeyCode::Enter => vec![AppEvent::SaveAndQuit],
            KeyCode::Char('d' | 'D' | 'n' | 'N') => vec![AppEvent::ForceQuit],
            KeyCode::Char('c' | 'C') | KeyCode::Esc => {
                vec![AppEvent::ChangeFocus(FocusableComponent::Editor)]
            }
            _ => vec![],
        }
    }

    /// Renders the dialog as a centered modal over the editor.
    pub fn render(&self, file_label: &str, area: Rect, buf: &mut Buffer) {
        let modal_area = quit_confirm_rect(area);
        let key_style = Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);

        Clear.render(modal_area, buf);

        let lines = vec![
            Line::from(format!("Unsaved changes in {file_label}")),
            Line::from(""),
            Line::from(vec![
                Span::styled("[s]", key_style),
                Span::raw("ave  "),
                Span::styled("[d]", key_style),
                Span::raw("iscard  "),
                Span::styled("[c]", key_style),
                Span::raw("ancel"),
            ]),
        ];

        Paragraph::new(lines)
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(Color::Yellow))
                    .title(" Quit? ")
                    .title_alignment(Alignment::Center),
            )
            .alignment(Alignment::Center)
            .render(modal_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn should_emit_save_and_quit_on_s_or_enter() {
        let dialog = QuitConfirm::new();

        assert_eq!(
            dialog.handle_key(key(KeyCode::Char('s'))),
            vec![AppEvent::SaveAndQuit]
        );
        assert_eq!(
            dialog.handle_key(key(KeyCode::Enter)),
            vec![AppEvent::SaveAndQuit]
        );
    }

    #[test]
    fn should_emit_force_quit_on_d() {
        let dialog = QuitConfirm::new();

        assert_eq!(
            dialog.handle_key(key(KeyCode::Char('d'))),
            vec![AppEvent::ForceQuit]
        );
    }

    #[test]
    fn should_return_to_editor_on_esc_or_c() {
        let dialog = QuitConfirm::new();
        let back = vec![AppEvent::ChangeFocus(FocusableComponent::Editor)];

        assert_eq!(dialog.handle_key(key(KeyCode::Esc)), back);
        assert_eq!(dialog.handle_key(key(KeyCode::Char('c'))), back);
    }

    #[test]
    fn should_ignore_other_keys() {
        let dialog = QuitConfirm::new();

        assert!(dialog.handle_key(key(KeyCode::Char('x'))).is_empty());
    }

    #[test]
    fn should_center_dialog_on_screen() {
        let modal = quit_confirm_rect(Rect::new(0, 0, 80, 24));

        assert_eq!(modal.width, DIALOG_MAX_WIDTH);
        assert_eq!(modal.x, 17);
        assert_eq!(modal.y, 9);
    }
}
