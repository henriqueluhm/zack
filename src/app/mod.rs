use crate::app::buffer::{Buffer, BufferEvent};
use crate::app::cursor::Cursor;
use crate::app::file::File;
use crate::app::leader::Leader;
use crate::app::modes::insert::InsertMode;
use crate::app::modes::normal::NormalMode;
use crate::app::modes::visual::VisualMode;
use crate::app::modes::{EditorMode, Mode};
use crate::app::notification::{NotificationEvent, NotificationState};
use crate::app::operator::{Operator, OperatorTarget, operator_range};
use crate::app::register::{Register, RegisterEvent};
use crate::app::undo::{EditSnapshot, UndoHistory, UndoRedoAction};
use crate::app::viewport::Viewport;
use crate::event::{AppEvent, Event, EventHandler};
use crate::event::{CursorEvent, FileEvent};
use crate::types::range::RangeKind;
use crate::ui::components::FocusableComponent;
use crate::ui::components::editor::Editor;
use crate::ui::components::filename_prompt::FilenamePrompt;
use crate::ui::components::notification::NotificationHistory;
use crate::ui::components::quit_confirm::QuitConfirm;
use ratatui::DefaultTerminal;
use ratatui::Frame;
use std::path::PathBuf;

pub mod buffer;
pub mod cursor;
pub mod file;
pub mod leader;
pub mod modes;
pub mod notification;
pub mod operator;
pub mod register;
pub mod undo;
pub mod viewport;

#[derive(Debug)]
pub struct App {
    running: bool,
    focus: FocusableComponent,
    mode: Box<dyn Mode>,
    cursor: Cursor,
    buffer: Buffer,
    file: File,
    event_handler: EventHandler,
    filename_prompt: FilenamePrompt,
    quit_confirm: QuitConfirm,
    /// Set by "save and quit" so the app exits once the pending save succeeds.
    quit_after_save: bool,
    notifications: NotificationState,
    notification_history: NotificationHistory,
    leader: Leader,
    viewport: Viewport,
    view_height: usize,
    undo: UndoHistory,
    register: Register,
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
            quit_confirm: QuitConfirm::new(),
            quit_after_save: false,
            notifications: NotificationState::new(),
            notification_history: NotificationHistory::new(),
            leader: Leader::new(),
            viewport: Viewport::default(),
            view_height: 24,
            undo: UndoHistory::new(),
            register: Register::new(),
        }
    }

    pub(crate) fn focus(&self) -> FocusableComponent {
        self.focus
    }

    pub(crate) fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    pub(crate) fn file(&self) -> &File {
        &self.file
    }

    pub(crate) fn mode(&self) -> &dyn Mode {
        self.mode.as_ref()
    }

    pub(crate) fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    pub(crate) fn cursor_position(&self) -> crate::types::position::Position {
        self.cursor.position()
    }

    pub(crate) fn filename_prompt(&self) -> &FilenamePrompt {
        &self.filename_prompt
    }

    pub(crate) fn quit_confirm(&self) -> &QuitConfirm {
        &self.quit_confirm
    }

    pub(crate) fn notifications(&self) -> &NotificationState {
        &self.notifications
    }

    pub(crate) fn notification_history(&self) -> &NotificationHistory {
        &self.notification_history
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
        let total_lines = self.buffer.len_lines();
        let text_area = Editor::text_area(area, total_lines);
        self.view_height = text_area.height as usize;
        self.viewport.ensure_cursor_visible(
            &self.cursor.position(),
            text_area.width as usize,
            text_area.height as usize,
        );

        frame.render_widget(&*self, area);

        if self.focus == FocusableComponent::Editor
            && let Err(err) = self.cursor.render_cursor(
                frame,
                self.mode.get_current_mode(),
                text_area,
                &self.viewport,
            )
        {
            log::warn!("failed to set terminal cursor style: {err}");
        }
    }

    fn handle_event(&mut self) -> color_eyre::Result<()> {
        match self.event_handler.next()? {
            Event::Tick => self.tick(),
            Event::Crossterm(event) => self.handle_crossterm_event(event),
        }

        Ok(())
    }

    fn handle_crossterm_event(&mut self, event: crossterm::event::Event) {
        match event {
            crossterm::event::Event::Paste(text) => self.handle_paste(text),
            crossterm::event::Event::Key(key_event) => match self.focus {
                FocusableComponent::FilenamePrompt => {
                    let events = self.filename_prompt.handle_key(key_event);
                    self.dispatch_app_events(events);
                }
                FocusableComponent::QuitConfirm => {
                    let events = self.quit_confirm.handle_key(key_event);
                    self.dispatch_app_events(events);
                }
                FocusableComponent::NotificationHistory => {
                    let history_len = self.notifications.history().len();
                    let events = self.notification_history.handle_key(key_event, history_len);
                    self.dispatch_app_events(events);
                }
                FocusableComponent::Editor => {
                    if self.mode.get_current_mode() == EditorMode::Normal {
                        let (consumed, events) = self.leader.handle_key(key_event);
                        if consumed {
                            self.dispatch_app_events(events);
                            return;
                        }
                    }

                    let cursor_pos = self.cursor.position();
                    let events = self.mode.handle_key(key_event, cursor_pos);
                    self.dispatch_app_events(events);
                }
            },
            _ => {}
        }
    }

    fn handle_paste(&mut self, text: String) {
        if self.focus != FocusableComponent::Editor {
            return;
        }

        let cursor_pos = self.cursor.position();
        let events = self.mode.handle_paste(text, cursor_pos);
        self.dispatch_app_events(events);
    }

    fn dispatch_app_events(&mut self, events: impl IntoIterator<Item = AppEvent>) {
        let mut queue: Vec<AppEvent> = events.into_iter().collect();

        while let Some(event) = queue.pop() {
            queue.extend(self.apply_app_event(event));
        }
    }

    fn apply_app_event(&mut self, event: AppEvent) -> Vec<AppEvent> {
        match event {
            AppEvent::Cursor(cursor_event) => match cursor_event {
                CursorEvent::HalfPageDown => {
                    self.viewport
                        .half_page_down(&mut self.cursor, &self.buffer, self.view_height);
                    vec![]
                }
                CursorEvent::HalfPageUp => {
                    self.viewport
                        .half_page_up(&mut self.cursor, &self.buffer, self.view_height);
                    vec![]
                }
                CursorEvent::ScrollLineCenter => {
                    self.viewport.scroll_cursor_line_center(
                        &self.cursor,
                        &self.buffer,
                        self.view_height,
                    );
                    vec![]
                }
                CursorEvent::ScrollLineTop => {
                    self.viewport.scroll_cursor_line_top(
                        &self.cursor,
                        &self.buffer,
                        self.view_height,
                    );
                    vec![]
                }
                CursorEvent::ScrollLineBottom => {
                    self.viewport.scroll_cursor_line_bottom(
                        &self.cursor,
                        &self.buffer,
                        self.view_height,
                    );
                    vec![]
                }
                other => self.cursor.handle_event(other, &self.buffer),
            },

            AppEvent::Buffer(buffer_event) => {
                self.undo
                    .record_before_edit(self.buffer.rope_snapshot(), self.cursor.position());
                self.file.mark_dirty();
                self.buffer.handle_event(buffer_event)
            }

            AppEvent::History(action) => match action {
                UndoRedoAction::Undo => {
                    self.undo_last_edit();
                    vec![]
                }
                UndoRedoAction::Redo => {
                    self.redo_last_edit();
                    vec![]
                }
            },

            AppEvent::File(file_event) => {
                let events = self.file.handle_event(file_event, &self.buffer);
                if self.quit_after_save && !self.file.is_dirty() {
                    self.quit();
                }
                events
            }

            AppEvent::ChangeFocus(component) => {
                // Returning to the editor (e.g. cancelling the save-as prompt or a
                // failed save) abandons any pending "save and quit".
                if component == FocusableComponent::Editor {
                    self.quit_after_save = false;
                }
                self.focus = component;
                vec![]
            }

            AppEvent::ChangeToMode(new_mode) => {
                self.set_editor_mode(new_mode);
                vec![]
            }

            AppEvent::Notification(notification_event) => {
                self.handle_notification_event(notification_event);
                vec![]
            }

            AppEvent::Register(register_event) => self.handle_register_event(register_event),

            AppEvent::Operate(operator, target) => self.apply_operator(operator, target),

            AppEvent::Quit => {
                if self.file.is_dirty() {
                    self.focus = FocusableComponent::QuitConfirm;
                } else {
                    self.quit();
                }
                vec![]
            }

            AppEvent::ForceQuit => {
                self.quit();
                vec![]
            }

            AppEvent::SaveAndQuit => {
                self.focus = FocusableComponent::Editor;
                self.quit_after_save = true;
                vec![AppEvent::File(FileEvent::Save)]
            }
        }
    }

    fn set_editor_mode(&mut self, mode: EditorMode) {
        self.mode = match mode {
            EditorMode::Insert => Box::new(InsertMode),
            EditorMode::Normal => Box::new(NormalMode::new()),
            EditorMode::Visual => {
                Box::new(VisualMode::new(self.cursor.position(), RangeKind::Charwise))
            }
            EditorMode::VisualLine => {
                Box::new(VisualMode::new(self.cursor.position(), RangeKind::Linewise))
            }
        };
    }

    fn handle_notification_event(&mut self, event: NotificationEvent) {
        if matches!(event, NotificationEvent::OpenHistory) {
            self.notification_history.reset_scroll();
        }

        self.notifications.handle_event(event);
    }

    /// Yanks the operator's range, then deletes it (`d`, `c`) and enters Insert
    /// mode (`c`).
    fn apply_operator(&mut self, operator: Operator, target: OperatorTarget) -> Vec<AppEvent> {
        let cursor = self.cursor.position();
        let Some(range) = operator_range(operator, target, cursor, &self.buffer) else {
            return vec![];
        };

        self.register.yank(&self.buffer, &range);

        // The queue is LIFO: the delete (and the cursor move it emits) runs before
        // the switch to Insert mode.
        match operator {
            Operator::Yank => {
                let start = range.start();
                vec![AppEvent::Cursor(CursorEvent::SetPosition {
                    line: start.line(),
                    col: match range.kind() {
                        RangeKind::Charwise => start.col(),
                        RangeKind::Linewise => cursor.col(),
                    },
                })]
            }
            Operator::Delete if range.is_empty() => vec![],
            Operator::Delete => vec![AppEvent::Buffer(BufferEvent::DeleteRange(range))],
            Operator::Change => vec![
                AppEvent::ChangeToMode(EditorMode::Insert),
                AppEvent::Buffer(BufferEvent::DeleteRange(range)),
            ],
        }
    }

    fn handle_register_event(&mut self, event: RegisterEvent) -> Vec<AppEvent> {
        match event {
            RegisterEvent::PasteAfter { cursor } => self
                .register
                .paste_after(&self.buffer, cursor)
                .map(|(text, position)| {
                    vec![AppEvent::Buffer(BufferEvent::InsertText { text, position })]
                })
                .unwrap_or_default(),
            RegisterEvent::PasteBefore { cursor } => self
                .register
                .paste_before(cursor)
                .map(|(text, position)| {
                    vec![AppEvent::Buffer(BufferEvent::InsertText { text, position })]
                })
                .unwrap_or_default(),
        }
    }

    fn undo_last_edit(&mut self) {
        let current = EditSnapshot {
            rope: self.buffer.rope_snapshot(),
            cursor: self.cursor.position(),
        };
        let Some(snapshot) = self.undo.undo(current) else {
            return;
        };
        self.apply_snapshot(snapshot);
    }

    fn redo_last_edit(&mut self) {
        let current = EditSnapshot {
            rope: self.buffer.rope_snapshot(),
            cursor: self.cursor.position(),
        };
        let Some(snapshot) = self.undo.redo(current) else {
            return;
        };
        self.apply_snapshot(snapshot);
    }

    fn apply_snapshot(&mut self, snapshot: EditSnapshot) {
        self.buffer.restore_rope(snapshot.rope);
        self.file.mark_dirty();
        let _ = self.cursor.handle_event(
            CursorEvent::SetPosition {
                line: snapshot.cursor.line(),
                col: snapshot.cursor.col(),
            },
            &self.buffer,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::undo::UndoRedoAction;
    use crate::event::RegisterEvent;
    use crate::types::position::Position;

    fn set_cursor(app: &mut App, line: usize, col: usize) {
        app.dispatch_app_events([AppEvent::Cursor(CursorEvent::SetPosition { line, col })]);
    }

    #[test]
    fn should_move_cursor_synchronously_after_insert_char() {
        let mut app = App::new(String::from("hello"), None);

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: 'x',
            position: Position::new(0, 0),
        })]);

        assert_eq!(app.buffer().content(), "xhello");
        assert_eq!(app.cursor.position(), Position::new(0, 1));
    }

    #[test]
    fn should_insert_large_pasted_text_in_one_edit() {
        let mut app = App::new(String::from(""), None);
        let paste = "lorem ipsum ".repeat(10_000);

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertText {
            text: paste.clone(),
            position: Position::new(0, 0),
        })]);

        assert_eq!(app.buffer().content(), paste);
        assert_eq!(
            app.cursor.position(),
            Position::new(0, paste.chars().count())
        );
    }

    #[test]
    fn should_undo_last_buffer_edit_and_restore_cursor() {
        let mut app = App::new(String::from("hello"), None);
        set_cursor(&mut app, 0, 5);

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '!',
            position: Position::new(0, 5),
        })]);

        assert_eq!(app.buffer().content(), "hello!");

        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Undo)]);

        assert_eq!(app.buffer().content(), "hello");
        assert_eq!(app.cursor.position(), Position::new(0, 5));
    }

    #[test]
    fn should_redo_last_undone_edit() {
        let mut app = App::new(String::from("hello"), None);
        set_cursor(&mut app, 0, 5);

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '!',
            position: Position::new(0, 5),
        })]);
        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Undo)]);
        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Redo)]);

        assert_eq!(app.buffer().content(), "hello!");
        assert_eq!(app.cursor.position(), Position::new(0, 6));
    }

    #[test]
    fn should_mark_file_dirty_after_buffer_edit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("app_dirty.txt");
        std::fs::write(&path, "saved").expect("write");
        let mut app = App::new(String::from("saved"), Some(path.clone()));

        assert!(!app.file().is_dirty());

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '!',
            position: Position::new(0, 5),
        })]);

        assert!(app.file().is_dirty());
        assert_eq!(app.file().title_label(), "● app_dirty.txt");
    }

    #[test]
    fn should_open_blank_line_below_via_o_key_flow() {
        let mut app = App::new(String::from("hello"), None);

        app.dispatch_app_events([
            AppEvent::Buffer(BufferEvent::OpenLineBelow { line: 0 }),
            AppEvent::ChangeToMode(crate::app::modes::EditorMode::Insert),
        ]);

        assert_eq!(app.buffer().content(), "hello\n");
    }

    #[test]
    fn should_noop_undo_when_history_empty() {
        let mut app = App::new(String::from("hello"), None);

        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Undo)]);

        assert_eq!(app.buffer().content(), "hello");
    }

    #[test]
    fn should_clear_redo_stack_after_new_edit_following_undo() {
        let mut app = App::new(String::from("hi"), None);

        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '!',
            position: Position::new(0, 2),
        })]);
        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Undo)]);
        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '?',
            position: Position::new(0, 2),
        })]);

        assert_eq!(app.undo.redo_len(), 0);
    }

    #[test]
    fn should_yank_line_without_modifying_buffer() {
        let mut app = App::new(String::from("alpha\nbeta\ngamma"), None);

        app.dispatch_app_events([AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]);

        assert_eq!(app.buffer().content(), "alpha\nbeta\ngamma");
    }

    #[test]
    fn should_paste_yanked_line_below_cursor_on_p() {
        let mut app = App::new(String::from("alpha\nbeta\ngamma"), None);
        set_cursor(&mut app, 1, 0);
        app.dispatch_app_events([AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]);
        set_cursor(&mut app, 0, 0);
        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteAfter {
            cursor: Position::new(0, 0),
        })]);

        assert_eq!(app.buffer().content(), "alpha\nbeta\nbeta\ngamma");
    }

    #[test]
    fn should_paste_yanked_line_above_cursor_on_uppercase_p() {
        let mut app = App::new(String::from("alpha\nbeta\ngamma"), None);
        set_cursor(&mut app, 1, 0);
        app.dispatch_app_events([AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]);
        set_cursor(&mut app, 2, 0);
        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteBefore {
            cursor: Position::new(2, 0),
        })]);

        assert_eq!(app.buffer().content(), "alpha\nbeta\nbeta\ngamma");
    }

    #[test]
    fn should_paste_yanked_line_below_last_line_on_p() {
        let mut app = App::new(String::from("alpha\nbeta\ngamma"), None);
        set_cursor(&mut app, 1, 0);
        app.dispatch_app_events([AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]);
        set_cursor(&mut app, 2, 0);
        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteAfter {
            cursor: Position::new(2, 0),
        })]);

        assert_eq!(app.buffer().content(), "alpha\nbeta\ngamma\nbeta\n");
    }

    #[test]
    fn should_noop_paste_when_register_empty() {
        let mut app = App::new(String::from("hello"), None);

        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteAfter {
            cursor: Position::new(0, 0),
        })]);

        assert_eq!(app.buffer().content(), "hello");
    }

    fn dirty_app_with_path(dir: &tempfile::TempDir) -> (App, PathBuf) {
        let path = dir.path().join("quit.txt");
        std::fs::write(&path, "saved").expect("write");
        let mut app = App::new(String::from("saved"), Some(path.clone()));
        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: '!',
            position: Position::new(0, 5),
        })]);
        (app, path)
    }

    #[test]
    fn should_quit_immediately_when_clean() {
        let mut app = App::new(String::from("hello"), None);

        app.dispatch_app_events([AppEvent::Quit]);

        assert!(!app.running);
    }

    #[test]
    fn should_show_quit_confirm_when_dirty() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (mut app, _) = dirty_app_with_path(&dir);

        app.dispatch_app_events([AppEvent::Quit]);

        assert!(app.running);
        assert_eq!(app.focus(), FocusableComponent::QuitConfirm);
    }

    #[test]
    fn should_discard_and_quit_on_force_quit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (mut app, path) = dirty_app_with_path(&dir);

        app.dispatch_app_events([AppEvent::Quit, AppEvent::ForceQuit]);

        assert!(!app.running);
        assert_eq!(std::fs::read_to_string(path).expect("read"), "saved");
    }

    #[test]
    fn should_return_to_editor_on_cancel() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (mut app, _) = dirty_app_with_path(&dir);

        app.dispatch_app_events([AppEvent::Quit]);
        app.dispatch_app_events([AppEvent::ChangeFocus(FocusableComponent::Editor)]);

        assert!(app.running);
        assert_eq!(app.focus(), FocusableComponent::Editor);
    }

    #[test]
    fn should_save_then_quit_on_save_and_quit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let (mut app, path) = dirty_app_with_path(&dir);

        app.dispatch_app_events([AppEvent::SaveAndQuit]);

        assert!(!app.running);
        assert_eq!(std::fs::read_to_string(path).expect("read"), "saved!");
    }

    #[test]
    fn should_prompt_for_filename_then_quit_after_save_as() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("new.txt");
        let mut app = App::new(String::from(""), None);
        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: 'x',
            position: Position::new(0, 0),
        })]);

        app.dispatch_app_events([AppEvent::SaveAndQuit]);
        assert!(app.running);
        assert_eq!(app.focus(), FocusableComponent::FilenamePrompt);

        app.filename_prompt.input = path.to_string_lossy().into_owned();
        let events = app
            .filename_prompt
            .handle_key(crossterm::event::KeyEvent::from(
                crossterm::event::KeyCode::Enter,
            ));
        app.dispatch_app_events(events);

        assert!(!app.running);
        assert_eq!(std::fs::read_to_string(path).expect("read"), "x");
    }

    #[test]
    fn should_not_quit_after_cancelling_filename_prompt() {
        let mut app = App::new(String::from(""), None);
        app.dispatch_app_events([AppEvent::Buffer(BufferEvent::InsertChar {
            ch: 'x',
            position: Position::new(0, 0),
        })]);

        app.dispatch_app_events([AppEvent::SaveAndQuit]);
        let events = app
            .filename_prompt
            .handle_key(crossterm::event::KeyEvent::from(
                crossterm::event::KeyCode::Esc,
            ));
        app.dispatch_app_events(events);

        assert!(app.running);
        assert!(!app.quit_after_save);
    }

    fn operate(app: &mut App, operator: Operator, motion: crate::app::cursor::Motion) {
        app.dispatch_app_events([AppEvent::Operate(operator, OperatorTarget::Motion(motion))]);
    }

    #[test]
    fn should_delete_word_with_dw() {
        let mut app = App::new(String::from("foo bar baz"), None);
        set_cursor(&mut app, 0, 4);

        operate(
            &mut app,
            Operator::Delete,
            crate::app::cursor::Motion::WordForward,
        );

        assert_eq!(app.buffer().content(), "foo baz");
        assert_eq!(app.cursor.position(), Position::new(0, 4));
    }

    #[test]
    fn should_change_word_and_enter_insert_mode_with_cw() {
        let mut app = App::new(String::from("foo bar"), None);

        operate(
            &mut app,
            Operator::Change,
            crate::app::cursor::Motion::WordForward,
        );

        assert_eq!(app.buffer().content(), " bar");
        assert_eq!(app.mode().get_current_mode(), EditorMode::Insert);
        assert_eq!(app.cursor.position(), Position::new(0, 0));
    }

    #[test]
    fn should_move_line_with_dd_then_p() {
        let mut app = App::new(String::from("one\ntwo\nthree"), None);

        app.dispatch_app_events([AppEvent::Operate(Operator::Delete, OperatorTarget::Line)]);
        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteAfter {
            cursor: app.cursor.position(),
        })]);

        assert_eq!(app.buffer().content(), "two\none\nthree");
    }

    #[test]
    fn should_paste_deleted_word_with_p() {
        let mut app = App::new(String::from("ab cd"), None);

        operate(
            &mut app,
            Operator::Delete,
            crate::app::cursor::Motion::WordForward,
        );
        app.dispatch_app_events([AppEvent::Register(RegisterEvent::PasteAfter {
            cursor: app.cursor.position(),
        })]);

        assert_eq!(app.buffer().content(), "cab d");
    }

    #[test]
    fn should_yank_without_modifying_buffer_and_move_to_range_start() {
        let mut app = App::new(String::from("foo bar"), None);
        set_cursor(&mut app, 0, 6);

        operate(
            &mut app,
            Operator::Yank,
            crate::app::cursor::Motion::WordBackward,
        );

        assert_eq!(app.buffer().content(), "foo bar");
        assert_eq!(app.cursor.position(), Position::new(0, 4));
        assert!(!app.file().is_dirty());
    }

    #[test]
    fn should_undo_operator_delete_in_one_step() {
        let mut app = App::new(String::from("a\nb\nc"), None);

        operate(&mut app, Operator::Delete, crate::app::cursor::Motion::Down);
        assert_eq!(app.buffer().content(), "c");

        app.dispatch_app_events([AppEvent::History(UndoRedoAction::Undo)]);
        assert_eq!(app.buffer().content(), "a\nb\nc");
    }

    #[test]
    fn should_noop_when_operator_motion_fails() {
        let mut app = App::new(String::from("abc"), None);

        operate(
            &mut app,
            Operator::Delete,
            crate::app::cursor::Motion::FindForward('z'),
        );

        assert_eq!(app.buffer().content(), "abc");
        assert!(!app.file().is_dirty());
    }

    fn press(app: &mut App, keys: &str) {
        for ch in keys.chars() {
            let key = crossterm::event::KeyEvent::from(crossterm::event::KeyCode::Char(ch));
            app.handle_crossterm_event(crossterm::event::Event::Key(key));
        }
    }

    #[test]
    fn should_delete_charwise_selection_in_visual_mode() {
        let mut app = App::new(String::from("foo bar baz"), None);
        set_cursor(&mut app, 0, 4);

        press(&mut app, "ved");

        assert_eq!(app.buffer().content(), "foo  baz");
        assert_eq!(app.mode().get_current_mode(), EditorMode::Normal);
    }

    #[test]
    fn should_select_backward_from_anchor() {
        let mut app = App::new(String::from("foo bar"), None);
        set_cursor(&mut app, 0, 5);

        press(&mut app, "vbd");

        assert_eq!(app.buffer().content(), "foo r");
    }

    #[test]
    fn should_delete_lines_in_visual_line_mode() {
        let mut app = App::new(String::from("a\nb\nc\nd"), None);
        set_cursor(&mut app, 1, 0);

        press(&mut app, "Vjd");

        assert_eq!(app.buffer().content(), "a\nd");
    }

    #[test]
    fn should_change_selection_and_enter_insert_mode() {
        let mut app = App::new(String::from("foo bar"), None);

        press(&mut app, "vec");

        assert_eq!(app.buffer().content(), " bar");
        assert_eq!(app.mode().get_current_mode(), EditorMode::Insert);
    }

    #[test]
    fn should_yank_selection_and_paste_it() {
        let mut app = App::new(String::from("foo bar"), None);

        press(&mut app, "veyP");

        assert_eq!(app.buffer().content(), "foofoo bar");
    }

    #[test]
    fn should_highlight_selection_when_rendering() {
        use ratatui::widgets::Widget;

        let mut app = App::new(String::from("hello world"), None);
        press(&mut app, "vl");
        let area = ratatui::layout::Rect::new(0, 0, 40, 10);
        let text = Editor::text_area(area, app.buffer().len_lines());
        let mut buf = ratatui::buffer::Buffer::empty(area);

        (&app).render(area, &mut buf);

        let bg = |x: u16| buf[(text.x + x, text.y)].bg;
        assert_eq!(bg(0), ratatui::style::Color::DarkGray);
        assert_eq!(bg(1), ratatui::style::Color::DarkGray);
        assert_ne!(bg(2), ratatui::style::Color::DarkGray);
    }
}
