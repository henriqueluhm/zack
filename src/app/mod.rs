use crate::app::buffer::{Buffer, BufferEvent};
use crate::app::cursor::Cursor;
use crate::app::file::File;
use crate::app::leader::Leader;
use crate::app::modes::normal::NormalMode;
use crate::app::modes::{EditorMode, Mode, change_mode};
use crate::app::notification::{NotificationEvent, NotificationState};
use crate::app::undo::{EditSnapshot, UndoHistory};
use crate::app::viewport::Viewport;
use crate::event::CursorEvent;
use crate::event::{AppEvent, Event, EventHandler};
use crate::ui::components::FocusableComponent;
use crate::ui::components::editor::Editor;
use crate::ui::components::filename_prompt::FilenamePrompt;
use crate::ui::components::notification::NotificationHistory;
use ratatui::DefaultTerminal;
use ratatui::Frame;
use std::path::PathBuf;

pub mod buffer;
pub mod cursor;
pub mod file;
pub mod leader;
pub mod modes;
pub mod notification;
pub mod undo;
pub mod viewport;

#[derive(Debug)]
pub struct App {
    pub running: bool,
    pub focus: FocusableComponent,
    pub mode: Box<dyn Mode>,
    pub cursor: Cursor,
    pub buffer: Buffer,
    pub file: File,
    pub event_handler: EventHandler,
    pub filename_prompt: FilenamePrompt,
    pub notifications: NotificationState,
    pub notification_history: NotificationHistory,
    pub leader: Leader,
    pub viewport: Viewport,
    pub undo: UndoHistory,
}

impl Default for App {
    fn default() -> Self {
        Self::new(String::from(""), None)
    }
}

impl App {
    pub fn new(initial_text: String, maybe_path: Option<PathBuf>) -> Self {
        Self {
            running: true,
            buffer: Buffer::new(initial_text),
            file: File::new(maybe_path),
            mode: Box::new(NormalMode::new()),
            cursor: Cursor::new(),
            event_handler: EventHandler::new(),
            focus: FocusableComponent::Editor,
            filename_prompt: FilenamePrompt::new(),
            notifications: NotificationState::new(),
            notification_history: NotificationHistory::new(),
            leader: Leader::new(),
            viewport: Viewport::default(),
            undo: UndoHistory::new(),
        }
    }

    pub fn run(mut self, mut terminal: DefaultTerminal) -> color_eyre::Result<()> {
        while self.running {
            terminal.draw(|frame| self.render(frame))?;
            self.handle_event()?;
        }

        Ok(())
    }

    pub fn tick(&mut self) {
        self.notifications.tick();
        self.leader.tick();
    }

    pub fn quit(&mut self) {
        self.running = false;
    }

    fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let title = self.file.title_label();
        let mode_label = self.mode.get_mode_label();
        let content = Editor::content_area(area, &title, mode_label);
        self.viewport.ensure_cursor_visible(
            &self.cursor.position,
            content.width as usize,
            content.height as usize,
        );

        frame.render_widget(&*self, area);

        if self.focus == FocusableComponent::Editor {
            self.cursor.render_cursor(
                frame,
                self.mode.get_current_mode(),
                &title,
                mode_label,
                &self.viewport,
            );
        }
    }

    fn handle_event(&mut self) -> color_eyre::Result<()> {
        match self.event_handler.next()? {
            Event::Tick => self.tick(),
            Event::Crossterm(event) => self.handle_crossterm_event(event),
            Event::App(event) => self.handle_app_event(event),
        }

        Ok(())
    }

    fn handle_crossterm_event(&mut self, event: crossterm::event::Event) {
        if let crossterm::event::Event::Key(key_event) = event {
            match self.focus {
                FocusableComponent::FilenamePrompt => {
                    for event in self.filename_prompt.handle_key(key_event) {
                        self.event_handler.send(event);
                    }
                }
                FocusableComponent::NotificationHistory => {
                    let history_len = self.notifications.history().len();
                    for event in self.notification_history.handle_key(key_event, history_len) {
                        self.event_handler.send(event);
                    }
                }
                FocusableComponent::Editor => {
                    if self.mode.get_current_mode() == EditorMode::Normal {
                        let (consumed, events) = self.leader.handle_key(key_event);
                        if consumed {
                            for event in events {
                                self.event_handler.send(event);
                            }
                            return;
                        }
                    }

                    for event in self.mode.handle_key(key_event, self.cursor.position) {
                        self.event_handler.send(event);
                    }
                }
            }
        }
    }

    fn handle_app_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::Cursor(cursor_event) => {
                let next_events = self.cursor.handle_event(cursor_event, &self.buffer);
                self.dispatch_multiple_events(next_events);
            }

            AppEvent::Buffer(buffer_event) => match buffer_event {
                BufferEvent::Undo => self.undo_last_edit(),
                BufferEvent::Redo => self.redo_last_edit(),
                other => {
                    self.undo
                        .record_before_edit(self.buffer.content(), self.cursor.position);
                    let next_events = self.buffer.handle_event(other);
                    self.file.mark_dirty();
                    self.dispatch_multiple_events(next_events);
                }
            },

            AppEvent::File(file_event) => {
                let next_events = self.file.handle_event(file_event, &self.buffer);
                self.dispatch_multiple_events(next_events);
            }

            AppEvent::ChangeFocus(component) => self.focus = component,

            AppEvent::ChangeToMode(new_mode) => change_mode(new_mode, self),

            AppEvent::Notification(notification_event) => {
                self.handle_notification_event(notification_event);
            }

            AppEvent::Quit => self.quit(),
        }
    }

    fn handle_notification_event(&mut self, event: NotificationEvent) {
        match &event {
            NotificationEvent::OpenHistory => {
                self.notification_history.reset_scroll();
                self.focus = FocusableComponent::NotificationHistory;
            }
            NotificationEvent::CloseHistory
                if self.focus == FocusableComponent::NotificationHistory =>
            {
                self.focus = FocusableComponent::Editor;
            }
            _ => {}
        }

        self.notifications.handle_event(event);
    }

    fn dispatch_multiple_events(&mut self, events: Vec<AppEvent>) {
        for event in events {
            self.event_handler.send(event);
        }
    }

    fn undo_last_edit(&mut self) {
        let current = EditSnapshot {
            text: self.buffer.content(),
            cursor: self.cursor.position,
        };
        let Some(snapshot) = self.undo.undo(current) else {
            return;
        };
        self.apply_snapshot(snapshot);
    }

    fn redo_last_edit(&mut self) {
        let current = EditSnapshot {
            text: self.buffer.content(),
            cursor: self.cursor.position,
        };
        let Some(snapshot) = self.undo.redo(current) else {
            return;
        };
        self.apply_snapshot(snapshot);
    }

    fn apply_snapshot(&mut self, snapshot: EditSnapshot) {
        self.buffer.set_content(snapshot.text);
        self.file.mark_dirty();
        let _ = self.cursor.handle_event(
            CursorEvent::SetPosition {
                line: snapshot.cursor.line,
                col: snapshot.cursor.col,
            },
            &self.buffer,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::BufferEvent;
    use crate::types::position::Position;

    #[test]
    fn should_undo_last_buffer_edit_and_restore_cursor() {
        let mut app = App::new(String::from("hello"), None);
        app.cursor.position = Position::new(0, 5);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::InsertChar {
            char: '!',
            position: Position::new(0, 5),
        }));

        assert_eq!(app.buffer.content(), "hello!");

        app.handle_app_event(AppEvent::Buffer(BufferEvent::Undo));

        assert_eq!(app.buffer.content(), "hello");
        assert_eq!(app.cursor.position, Position::new(0, 5));
    }

    #[test]
    fn should_redo_last_undone_edit() {
        let mut app = App::new(String::from("hello"), None);
        app.cursor.position = Position::new(0, 5);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::InsertChar {
            char: '!',
            position: Position::new(0, 5),
        }));
        app.handle_app_event(AppEvent::Buffer(BufferEvent::Undo));
        app.handle_app_event(AppEvent::Buffer(BufferEvent::Redo));

        assert_eq!(app.buffer.content(), "hello!");
        assert_eq!(app.cursor.position, Position::new(0, 5));
    }

    #[test]
    fn should_mark_file_dirty_after_buffer_edit() {
        let path = std::path::PathBuf::from("test_app_dirty.txt");
        let _ = std::fs::write(&path, "saved");
        let mut app = App::new(String::from("saved"), Some(path.clone()));

        assert!(!app.file.dirty);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::InsertChar {
            char: '!',
            position: Position::new(0, 5),
        }));

        assert!(app.file.dirty);
        assert_eq!(app.file.title_label(), "● test_app_dirty.txt");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn should_open_blank_line_below_via_o_key_flow() {
        let mut app = App::new(String::from("hello"), None);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::OpenLineBelow { line: 0 }));
        app.handle_app_event(AppEvent::ChangeToMode(
            crate::app::modes::EditorMode::Insert,
        ));

        assert_eq!(app.buffer.content(), "hello\n");
    }

    #[test]
    fn should_noop_undo_when_history_empty() {
        let mut app = App::new(String::from("hello"), None);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::Undo));

        assert_eq!(app.buffer.content(), "hello");
    }

    #[test]
    fn should_clear_redo_stack_after_new_edit_following_undo() {
        let mut app = App::new(String::from("hi"), None);

        app.handle_app_event(AppEvent::Buffer(BufferEvent::InsertChar {
            char: '!',
            position: Position::new(0, 2),
        }));
        app.handle_app_event(AppEvent::Buffer(BufferEvent::Undo));
        app.handle_app_event(AppEvent::Buffer(BufferEvent::InsertChar {
            char: '?',
            position: Position::new(0, 2),
        }));

        assert_eq!(app.undo.redo_len(), 0);
    }
}
