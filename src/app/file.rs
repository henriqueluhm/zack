//! File management module for the Zack text editor.
//!
//! This module provides the [`File`] struct responsible for managing the
//! file path and saving the buffer content to disk. It defines
//! [`FileEvent`] variants to represent save operations, including saving
//! to the current path or saving as a new file.
//!
//! # Overview
//!
//! - `File` holds an optional path to the current file being edited.
//! - Handles events to save the buffer content to disk.
//! - If no path is set, requests focus change to the filename prompt UI.
//!
//! # Usage
//!
//! Create a `File` instance with an optional path, call `handle_event`
//! with save events to persist buffer content.

use crate::{
    app::buffer::Buffer,
    app::notification::{notify_error, notify_success},
    event::AppEvent,
    ui::components::FocusableComponent,
};
use std::path::PathBuf;

#[derive(Debug)]
/// Represents the currently loaded file in the editor.
pub struct File {
    /// Optional path to the file on disk.
    pub path: Option<PathBuf>,
    /// Whether buffer content differs from the last successful save.
    pub dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Events related to file operations.
pub enum FileEvent {
    /// Save the file to the existing path.
    Save,
    /// Save the file to a new specified path.
    SaveAs(PathBuf),
}

impl Default for File {
    /// Creates a new `File` with no path set.
    fn default() -> Self {
        Self::new(None)
    }
}

impl File {
    /// Creates a new `File` instance with an optional path.
    ///
    /// When a path is given but the file does not exist yet (e.g. `cargo run new.txt`),
    /// the buffer starts dirty so the title shows `● new.txt` until first save.
    pub fn new(path: Option<PathBuf>) -> Self {
        let dirty = path.as_ref().is_some_and(|p| !p.exists());

        Self { path, dirty }
    }

    /// Marks the buffer as modified since the last save.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Label shown in the editor title bar (filename + dirty indicator).
    pub fn title_label(&self) -> String {
        const DIRTY_PREFIX: &str = "● ";

        match &self.path {
            None => format!("{DIRTY_PREFIX}unsaved"),
            Some(path) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("untitled");
                if self.dirty {
                    format!("{DIRTY_PREFIX}{name}")
                } else {
                    name.to_string()
                }
            }
        }
    }

    /// Handles a file-related event and returns resulting app events.
    pub fn handle_event(&mut self, event: FileEvent, buffer: &Buffer) -> Vec<AppEvent> {
        let mut events = vec![];

        match event {
            FileEvent::Save => events.extend(self.save_file(buffer)),
            FileEvent::SaveAs(path) => {
                self.path = Some(path);

                events.extend(self.save_file(buffer))
            }
        }

        events
    }

    /// Saves the buffer content to the current file path if set.
    ///
    /// If no path is set, requests focus change to the filename prompt.
    fn save_file(&mut self, buffer: &Buffer) -> Vec<AppEvent> {
        match &self.path {
            Some(path) => match self.write_to_file(path, buffer) {
                Ok(_) => {
                    self.dirty = false;
                    vec![notify_success(format!("Saved {}", path.display()))]
                }
                Err(err) => vec![notify_error(format!("Failed to save: {err}"))],
            },

            None => vec![AppEvent::ChangeFocus(FocusableComponent::FilenamePrompt)],
        }
    }

    /// Writes the buffer content to disk at the specified path.
    /// # Errors
    ///
    /// Returns an `std::io::Error` if the write operation fails.
    fn write_to_file(&self, path: &PathBuf, buffer: &Buffer) -> std::io::Result<()> {
        let mut content = String::new();
        for line in buffer.lines() {
            content.push_str(&line.to_string());
        }

        std::fs::write(path, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;
    use crate::app::notification::{NotificationEvent, NotificationLevel};
    use std::path::PathBuf;

    fn create_buffer_with_text(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_create_file_with_none_path() {
        let file = File::default();

        assert!(file.path.is_none());
    }

    #[test]
    fn should_create_file_with_some_path() {
        let path = PathBuf::from("test.txt");
        let file = File::new(Some(path.clone()));

        assert_eq!(file.path, Some(path));
    }

    #[test]
    fn should_return_success_notification_when_saving_to_valid_path() {
        let path = PathBuf::from("test_save.txt");
        let mut file = File::new(Some(path.clone()));
        let buffer = create_buffer_with_text("Hello, Zack!");

        let _ = std::fs::remove_file(&path);

        let events = file.handle_event(FileEvent::Save, &buffer);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            AppEvent::Notification(NotificationEvent::Show {
                message,
                level: NotificationLevel::Success,
            }) if message.contains("test_save.txt")
        ));

        let saved_content = std::fs::read_to_string(&path).expect("File should exist");

        assert_eq!(saved_content, "Hello, Zack!");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn should_update_path_and_save_on_save_as() {
        let path = PathBuf::from("test_save_as.txt");
        let mut file = File::default();
        let buffer = create_buffer_with_text("New content");

        let _ = std::fs::remove_file(&path);

        let events = file.handle_event(FileEvent::SaveAs(path.clone()), &buffer);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            AppEvent::Notification(NotificationEvent::Show {
                level: NotificationLevel::Success,
                ..
            })
        ));
        assert_eq!(file.path, Some(path.clone()));

        let saved_content = std::fs::read_to_string(&path).expect("File should exist");

        assert_eq!(saved_content, "New content");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn should_emit_error_notification_when_save_fails() {
        let path = PathBuf::from("/proc/self/mem");
        let mut file = File::new(Some(path));
        let buffer = create_buffer_with_text("cannot save here");

        let events = file.handle_event(FileEvent::Save, &buffer);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            AppEvent::Notification(NotificationEvent::Show {
                level: NotificationLevel::Error,
                message,
            }) if message.contains("Failed to save")
        ));
    }

    #[test]
    fn should_request_focus_change_when_saving_without_path() {
        let mut file = File::default();
        let buffer = create_buffer_with_text("Some text");

        let events = file.handle_event(FileEvent::Save, &buffer);

        assert_eq!(
            events,
            vec![AppEvent::ChangeFocus(FocusableComponent::FilenamePrompt)]
        );
    }

    #[test]
    fn should_show_unsaved_title_when_no_path() {
        let file = File::default();

        assert_eq!(file.title_label(), "● unsaved");
    }

    #[test]
    fn should_show_filename_when_saved_and_clean() {
        let path = PathBuf::from("test_potato_title.txt");
        let _ = std::fs::write(&path, "spud");

        let file = File::new(Some(path.clone()));

        assert_eq!(file.title_label(), "test_potato_title.txt");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn should_show_dirty_prefix_when_modified() {
        let mut file = File::new(Some(PathBuf::from("Potato.txt")));
        file.dirty = true;

        assert_eq!(file.title_label(), "● Potato.txt");
    }

    #[test]
    fn should_show_dirty_prefix_when_path_given_but_file_missing() {
        let file = File::new(Some(PathBuf::from("nonexistent_zack_test.txt")));

        assert!(file.dirty);
        assert_eq!(file.title_label(), "● nonexistent_zack_test.txt");
    }

    #[test]
    fn should_not_mark_dirty_when_path_exists_on_disk() {
        let path = PathBuf::from("test_exists_on_disk.txt");
        let _ = std::fs::write(&path, "hello");

        let file = File::new(Some(path.clone()));

        assert!(!file.dirty);
        assert_eq!(file.title_label(), "test_exists_on_disk.txt");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn should_mark_dirty_when_edited() {
        let path = PathBuf::from("test_mark_dirty.txt");
        let _ = std::fs::write(&path, "x");
        let mut file = File::new(Some(path.clone()));

        assert!(!file.dirty);
        file.mark_dirty();
        assert!(file.dirty);
        assert_eq!(file.title_label(), "● test_mark_dirty.txt");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn should_clear_dirty_on_successful_save() {
        let path = PathBuf::from("test_dirty_clear.txt");
        let mut file = File::new(Some(path.clone()));
        let buffer = create_buffer_with_text("content");
        file.dirty = true;

        let _ = std::fs::remove_file(&path);
        file.handle_event(FileEvent::Save, &buffer);

        assert!(!file.dirty);
        assert_eq!(file.title_label(), "test_dirty_clear.txt");

        let _ = std::fs::remove_file(&path);
    }
}
