//! File path, dirty flag, and save/save-as operations.

use crate::{
    app::buffer::Buffer,
    app::notification::{notify_error, notify_success},
    event::AppEvent,
    ui::components::FocusableComponent,
};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct File {
    path: Option<PathBuf>,
    dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileEvent {
    /// Save the file to the existing path.
    Save,
    /// Save the file to a new specified path.
    SaveAs(PathBuf),
}

impl Default for File {
    fn default() -> Self {
        Self::new(None)
    }
}

impl File {
    /// When a path is given but the file does not exist yet (e.g. `cargo run new.txt`),
    /// the buffer starts dirty so the title shows `● new.txt` until first save.
    pub fn new(path: Option<PathBuf>) -> Self {
        let dirty = path.as_ref().is_some_and(|p| !p.exists());

        Self { path, dirty }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Bare filename for dialogs and messages (`untitled` when there is no path).
    pub fn display_name(&self) -> String {
        self.path()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("untitled")
            .to_string()
    }

    /// Label shown in the editor title bar (filename + dirty indicator).
    pub fn title_label(&self) -> String {
        const DIRTY_PREFIX: &str = "● ";

        match self.path() {
            None => format!("{DIRTY_PREFIX}unsaved"),
            Some(path) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("untitled");
                if self.is_dirty() {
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

    fn temp_file_path(name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(name);
        (dir, path)
    }

    #[test]
    fn should_create_file_with_none_path() {
        let file = File::default();

        assert!(file.path().is_none());
    }

    #[test]
    fn should_create_file_with_some_path() {
        let (_dir, path) = temp_file_path("test.txt");
        let file = File::new(Some(path.clone()));

        assert_eq!(file.path(), Some(path.as_path()));
    }

    #[test]
    fn should_return_success_notification_when_saving_to_valid_path() {
        let (_dir, path) = temp_file_path("save.txt");
        let mut file = File::new(Some(path.clone()));
        let buffer = create_buffer_with_text("Hello, Zack!");

        let events = file.handle_event(FileEvent::Save, &buffer);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            AppEvent::Notification(NotificationEvent::Show {
                message,
                level: NotificationLevel::Success,
            }) if message.contains("save.txt")
        ));

        let saved_content = std::fs::read_to_string(&path).expect("File should exist");

        assert_eq!(saved_content, "Hello, Zack!");
    }

    #[test]
    fn should_update_path_and_save_on_save_as() {
        let (_dir, path) = temp_file_path("save_as.txt");
        let mut file = File::default();
        let buffer = create_buffer_with_text("New content");

        let events = file.handle_event(FileEvent::SaveAs(path.clone()), &buffer);

        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            AppEvent::Notification(NotificationEvent::Show {
                level: NotificationLevel::Success,
                ..
            })
        ));
        assert_eq!(file.path(), Some(path.as_path()));

        let saved_content = std::fs::read_to_string(&path).expect("File should exist");

        assert_eq!(saved_content, "New content");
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
        let (_dir, path) = temp_file_path("potato_title.txt");
        std::fs::write(&path, "spud").expect("write");

        let file = File::new(Some(path.clone()));

        assert_eq!(file.title_label(), "potato_title.txt");
    }

    #[test]
    fn should_show_dirty_prefix_when_modified() {
        let (_dir, path) = temp_file_path("Potato.txt");
        std::fs::write(&path, "spud").expect("write");
        let mut file = File::new(Some(path));
        file.mark_dirty();

        assert_eq!(file.title_label(), "● Potato.txt");
    }

    #[test]
    fn should_show_dirty_prefix_when_path_given_but_file_missing() {
        let (_dir, path) = temp_file_path("nonexistent.txt");

        let file = File::new(Some(path.clone()));

        assert!(file.is_dirty());
        assert_eq!(file.title_label(), "● nonexistent.txt");
    }

    #[test]
    fn should_not_mark_dirty_when_path_exists_on_disk() {
        let (_dir, path) = temp_file_path("exists_on_disk.txt");
        std::fs::write(&path, "hello").expect("write");

        let file = File::new(Some(path.clone()));

        assert!(!file.is_dirty());
        assert_eq!(file.title_label(), "exists_on_disk.txt");
    }

    #[test]
    fn should_mark_dirty_when_edited() {
        let (_dir, path) = temp_file_path("mark_dirty.txt");
        std::fs::write(&path, "x").expect("write");
        let mut file = File::new(Some(path.clone()));

        assert!(!file.is_dirty());
        file.mark_dirty();
        assert!(file.is_dirty());
        assert_eq!(file.title_label(), "● mark_dirty.txt");
    }

    #[test]
    fn should_clear_dirty_on_successful_save() {
        let (_dir, path) = temp_file_path("dirty_clear.txt");
        let mut file = File::new(Some(path.clone()));
        let buffer = create_buffer_with_text("content");
        file.mark_dirty();

        file.handle_event(FileEvent::Save, &buffer);

        assert!(!file.is_dirty());
        assert_eq!(file.title_label(), "dirty_clear.txt");
    }
}
