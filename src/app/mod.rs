use crate::app::buffer::Buffer;
use crate::app::cursor::Cursor;
use crate::app::file::File;
use crate::app::leader::Leader;
use crate::app::modes::normal::NormalMode;
use crate::app::modes::{EditorMode, Mode, change_mode};
use crate::app::notification::{NotificationEvent, NotificationState};
use crate::event::{AppEvent, Event, EventHandler};
use crate::ui::components::FocusableComponent;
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
            mode: Box::new(NormalMode),
            cursor: Cursor::new(),
            event_handler: EventHandler::new(),
            focus: FocusableComponent::Editor,
            filename_prompt: FilenamePrompt::new(),
            notifications: NotificationState::new(),
            notification_history: NotificationHistory::new(),
            leader: Leader::new(),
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

    fn render(&self, frame: &mut Frame) {
        frame.render_widget(self, frame.area());

        self.cursor
            .render_cursor(frame, self.mode.get_current_mode())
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
                    for event in self
                        .notification_history
                        .handle_key(key_event, history_len)
                    {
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

            AppEvent::Buffer(buffer_event) => {
                let next_events = self.buffer.handle_event(buffer_event);
                self.dispatch_multiple_events(next_events);
            }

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
            NotificationEvent::CloseHistory => {
                if self.focus == FocusableComponent::NotificationHistory {
                    self.focus = FocusableComponent::Editor;
                }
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
}
