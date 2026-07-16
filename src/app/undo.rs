//! Undo/redo history for buffer edits (`u` / `Ctrl+r`).

use crate::types::position::Position;
use ropey::Rope;
use std::collections::VecDeque;

pub const MAX_HISTORY: usize = 100;

/// Undo or redo action handled at the app level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoRedoAction {
    Undo,
    Redo,
}

/// A saved buffer snapshot with cursor position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditSnapshot {
    pub rope: Rope,
    pub cursor: Position,
}

/// Undo and redo stacks of buffer snapshots.
#[derive(Debug, Default)]
pub struct UndoHistory {
    undo: VecDeque<EditSnapshot>,
    redo: VecDeque<EditSnapshot>,
}

impl UndoHistory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Saves the current state before applying a buffer edit; clears redo.
    pub fn record_before_edit(&mut self, rope: Rope, cursor: Position) {
        self.redo.clear();
        self.push_undo(EditSnapshot { rope, cursor });
    }

    /// Restores the previous state, stashing the current state on the redo stack.
    pub fn undo(&mut self, current: EditSnapshot) -> Option<EditSnapshot> {
        let target = self.undo.pop_back()?;
        self.push_redo(current);
        Some(target)
    }

    /// Re-applies an undone edit, stashing the current state on the undo stack.
    pub fn redo(&mut self, current: EditSnapshot) -> Option<EditSnapshot> {
        let target = self.redo.pop_back()?;
        self.push_undo(current);
        Some(target)
    }

    fn push_undo(&mut self, snapshot: EditSnapshot) {
        self.undo.push_back(snapshot);
        if self.undo.len() > MAX_HISTORY {
            self.undo.pop_front();
        }
    }

    fn push_redo(&mut self, snapshot: EditSnapshot) {
        self.redo.push_back(snapshot);
        if self.redo.len() > MAX_HISTORY {
            self.redo.pop_front();
        }
    }

    #[cfg(test)]
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    #[cfg(test)]
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(text: &str, line: usize, col: usize) -> EditSnapshot {
        EditSnapshot {
            rope: Rope::from_str(text),
            cursor: Position::new(line, col),
        }
    }

    #[test]
    fn should_restore_previous_state_on_undo() {
        let mut history = UndoHistory::new();
        history.record_before_edit(Rope::from_str("a"), Position::new(0, 1));

        let restored = history.undo(snap("ab", 0, 2)).expect("undo snapshot");

        assert_eq!(restored.rope.to_string(), "a");
        assert_eq!(history.redo_len(), 1);
    }

    #[test]
    fn should_restore_redo_state_on_redo() {
        let mut history = UndoHistory::new();
        history.record_before_edit(Rope::from_str("a"), Position::new(0, 1));
        let _ = history.undo(snap("ab", 0, 2));

        let restored = history.redo(snap("a", 0, 1)).expect("redo snapshot");

        assert_eq!(restored.rope.to_string(), "ab");
        assert_eq!(history.undo_len(), 1);
    }

    #[test]
    fn should_clear_redo_when_new_edit_recorded() {
        let mut history = UndoHistory::new();
        history.record_before_edit(Rope::from_str("a"), Position::new(0, 0));
        let _ = history.undo(snap("ab", 0, 1));
        assert_eq!(history.redo_len(), 1);

        history.record_before_edit(Rope::from_str("a"), Position::new(0, 0));

        assert_eq!(history.redo_len(), 0);
    }

    #[test]
    fn should_return_none_when_undo_stack_empty() {
        let mut history = UndoHistory::new();

        assert!(history.undo(snap("", 0, 0)).is_none());
    }

    #[test]
    fn should_return_none_when_redo_stack_empty() {
        let mut history = UndoHistory::new();

        assert!(history.redo(snap("a", 0, 0)).is_none());
    }
}
