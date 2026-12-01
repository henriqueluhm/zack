//! Filename prompt component rendering logic.
//!
//! Centered modal for entering a save path when the buffer has no file path yet.

use crate::event::AppEvent;
use crate::ui::components::FocusableComponent;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Style, Stylize},
    widgets::{Block, BorderType, Clear, Paragraph, Widget},
};
use std::path::PathBuf;

const PROMPT_HEIGHT: u16 = 3;

#[derive(Debug)]
pub struct FilenamePrompt {
    /// The current input from the user for the file name.
    pub input: String,
}

impl Default for FilenamePrompt {
    fn default() -> Self {
        Self::new()
    }
}

/// Width fraction for the save-as modal: wider on small terminals.
fn prompt_width_fraction(area_width: u16) -> f32 {
    if area_width < 30 {
        0.95
    } else if area_width < 60 {
        0.7
    } else {
        0.5
    }
}

/// Centers a compact modal sized for a single-line filename input.
fn filename_prompt_rect(area: Rect) -> Rect {
    let margin = if area.width < 40 || area.height < 15 {
        1
    } else {
        2
    };

    let max_width = area.width.saturating_sub(margin * 2).max(1);
    let max_height = area.height.saturating_sub(margin * 2).max(PROMPT_HEIGHT);
    let desired_width = ((area.width as f32) * prompt_width_fraction(area.width)).ceil() as u16;
    let width = desired_width.clamp(12.min(max_width), max_width);
    let height = PROMPT_HEIGHT.min(max_height);

    Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

impl FilenamePrompt {
    /// Creates a new `FilenamePrompt` with an empty input.
    pub fn new() -> Self {
        Self {
            input: String::new(),
        }
    }

    /// Handles a key event while the prompt is active.
    ///
    /// Returns a vector of `AppEvent`s that may trigger further actions:
    /// - `Esc`: Clears the input and returns focus to the editor.
    /// - `Enter`: If input is not empty, emits a `SaveAs` event and returns focus.
    /// - `Backspace`: Removes the last character in the input.
    /// - Character keys: Appends the character to the input.
    ///
    /// Other keys are ignored.
    pub fn handle_key(&mut self, key: KeyEvent) -> Vec<AppEvent> {
        match key.code {
            KeyCode::Esc => {
                self.input.clear();
                vec![AppEvent::ChangeFocus(FocusableComponent::Editor)]
            }
            KeyCode::Enter => {
                if self.input.is_empty() {
                    vec![]
                } else {
                    let path = PathBuf::from(&self.input);
                    self.input.clear();
                    // The app's event queue is LIFO: SaveAs runs before the focus change,
                    // so a pending "save and quit" can complete first.
                    vec![
                        AppEvent::ChangeFocus(FocusableComponent::Editor),
                        AppEvent::File(crate::app::file::FileEvent::SaveAs(path)),
                    ]
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
                vec![]
            }
            KeyCode::Char(c) => {
                self.input.push(c);
                vec![]
            }
            _ => vec![],
        }
    }

    /// Renders the save-as prompt as a centered modal over the editor.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let modal_area = filename_prompt_rect(area);

        Clear.render(modal_area, buf);

        Paragraph::new(self.input.as_str())
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(" Save as ")
                    .title_alignment(Alignment::Center),
            )
            .fg(Color::Yellow)
            .alignment(Alignment::Left)
            .render(modal_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::AppEvent;
    use crate::ui::components::FocusableComponent;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn should_append_char_to_input_on_char_key() {
        let mut prompt = FilenamePrompt::new();

        prompt.handle_key(key(KeyCode::Char('a')));
        prompt.handle_key(key(KeyCode::Char('b')));

        assert_eq!(prompt.input, "ab");
    }

    #[test]
    fn should_remove_last_char_on_backspace() {
        let mut prompt = FilenamePrompt::new();

        prompt.input = String::from("abc");
        prompt.handle_key(key(KeyCode::Backspace));

        assert_eq!(prompt.input, "ab");
    }

    #[test]
    fn should_do_nothing_on_backspace_when_input_empty() {
        let mut prompt = FilenamePrompt::new();

        prompt.input = String::new();
        prompt.handle_key(key(KeyCode::Backspace));

        assert_eq!(prompt.input, "");
    }

    #[test]
    fn should_clear_input_and_change_focus_on_esc() {
        let mut prompt = FilenamePrompt::new();

        prompt.input = String::from("filename.txt");

        let events = prompt.handle_key(key(KeyCode::Esc));

        assert!(events.contains(&AppEvent::ChangeFocus(FocusableComponent::Editor)));
        assert_eq!(prompt.input, "");
    }

    #[test]
    fn should_emit_saveas_and_clear_input_on_enter_with_non_empty_input() {
        let mut prompt = FilenamePrompt::new();

        prompt.input = String::from("file.txt");

        let events = prompt.handle_key(key(KeyCode::Enter));

        assert_eq!(prompt.input, "");
        assert!(matches!(
            events.iter().find(|e| matches!(e, AppEvent::File(_))),
            Some(AppEvent::File(_))
        ));
        assert!(events.contains(&AppEvent::ChangeFocus(FocusableComponent::Editor)));
    }

    #[test]
    fn should_do_nothing_on_enter_with_empty_input() {
        let mut prompt = FilenamePrompt::new();

        prompt.input = String::new();

        let events = prompt.handle_key(key(KeyCode::Enter));

        assert!(events.is_empty());
        assert_eq!(prompt.input, "");
    }

    #[test]
    fn should_do_nothing_on_other_keys() {
        let mut prompt = FilenamePrompt::new();

        let events = prompt.handle_key(key(KeyCode::Tab));

        assert!(events.is_empty());
    }

    #[test]
    fn should_center_prompt_modal_on_screen() {
        let area = Rect::new(0, 0, 80, 24);
        let modal = filename_prompt_rect(area);

        assert_eq!(modal.width, 40);
        assert_eq!(modal.height, PROMPT_HEIGHT);
        assert_eq!(modal.x, 20);
        assert_eq!(modal.y, 10);
    }

    #[test]
    fn should_use_nearly_full_width_on_small_terminals_for_prompt() {
        let area = Rect::new(0, 0, 24, 10);
        let modal = filename_prompt_rect(area);

        assert_eq!(modal.width, 22);
        assert_eq!(modal.x, 1);
        assert_eq!(modal.y, 3);
    }
}
