use crate::{event::AppEvent, types::position::Position};
use crossterm::event::KeyEvent;
use std::fmt::Debug;

pub mod insert;
pub mod normal;
pub mod visual;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Insert,
    Normal,
    Visual,
}

pub trait Mode: Debug {
    fn get_current_mode(&self) -> EditorMode;
    fn get_mode_label(&self) -> &'static str;
    fn handle_key(&mut self, key: KeyEvent, current_cursor_position: Position) -> Vec<AppEvent>;

    fn handle_paste(&mut self, text: String, cursor: Position) -> Vec<AppEvent> {
        let _ = (text, cursor);
        vec![]
    }
}
