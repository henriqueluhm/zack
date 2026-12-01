//! UI module for the Zack text editor.
//!
//! This module defines the global UI rendering logic and exports submodules like components.
//! It implements the [`Widget`] trait for the [`App`] struct, delegating rendering to appropriate components
//! based on application state.

use crate::{
    app::App,
    ui::components::{FocusableComponent, editor::Editor, notification::NotificationHistory},
};
use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

/// UI components such as `Editor`, `FilenamePrompt`, etc.
pub mod components;

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Editor::render(self, area, buf);

        let hide_toasts = matches!(
            self.focus(),
            FocusableComponent::NotificationHistory
                | FocusableComponent::FilenamePrompt
                | FocusableComponent::QuitConfirm
        );
        NotificationHistory::render_toasts(self.notifications(), area, buf, hide_toasts);

        if self.focus() == FocusableComponent::FilenamePrompt {
            self.filename_prompt().render(area, buf);
        }

        if self.focus() == FocusableComponent::QuitConfirm {
            self.quit_confirm()
                .render(&self.file().display_name(), area, buf);
        }

        if self.focus() == FocusableComponent::NotificationHistory {
            self.notification_history()
                .render_history_modal(self.notifications(), area, buf);
        }
    }
}
