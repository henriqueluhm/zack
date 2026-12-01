use crate::{
    event::AppEvent,
    types::{position::Position, range::Range},
};
use crossterm::event::KeyEvent;
use std::fmt::Debug;

pub mod insert;
pub(crate) mod keys;
pub mod normal;
pub mod visual;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Insert,
    Normal,
    Visual,
    VisualLine,
}

pub trait Mode: Debug {
    fn get_current_mode(&self) -> EditorMode;
    fn get_mode_label(&self) -> &'static str;
    fn handle_key(&mut self, key: KeyEvent, current_cursor_position: Position) -> Vec<AppEvent>;

    /// The selected text while in visual mode, for highlighting and operators.
    fn selection(&self, cursor: Position) -> Option<Range> {
        let _ = cursor;
        None
    }

    fn handle_paste(&mut self, text: String, cursor: Position) -> Vec<AppEvent> {
        let _ = (text, cursor);
        vec![]
    }
}
