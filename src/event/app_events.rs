//! Defines high-level application events used to coordinate editor behavior.
//!
//! This module exports the [`AppEvent`] enum, which wraps lower-level domain-specific
//! events (like [`BufferEvent`], [`CursorEvent`], and [`FileEvent`]) and higher-level
//! app signals.

use crate::{app::modes::EditorMode, ui::components::FocusableComponent};

/// Re-exports of domain-specific event types.
pub use crate::app::buffer::BufferEvent;
pub use crate::app::cursor::CursorEvent;
pub use crate::app::file::FileEvent;
pub use crate::app::notification::NotificationEvent;
pub use crate::app::operator::{Operator, OperatorTarget};
pub use crate::app::register::RegisterEvent;
pub use crate::app::undo::UndoRedoAction;

/// Represents a high-level application event.
///
/// Used in the event loop or message-passing system to drive state transitions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppEvent {
    /// Event related to buffer changes (editing, content modification).
    Buffer(BufferEvent),
    /// Event related to cursor movement or visibility.
    Cursor(CursorEvent),
    /// Event for file operations like save/load.
    File(FileEvent),
    /// Change focus to a specific UI component.
    ChangeFocus(FocusableComponent),
    /// Switch to a different editor mode (Insert, Normal, etc.).
    ChangeToMode(EditorMode),
    /// Request to quit; asks for confirmation if there are unsaved changes.
    Quit,
    /// Quit immediately, discarding unsaved changes.
    ForceQuit,
    /// Save the file, then quit once the save succeeds.
    SaveAndQuit,
    /// Show, dismiss, or browse user notifications.
    Notification(NotificationEvent),
    /// Yank or paste via the internal register.
    Register(RegisterEvent),
    /// Apply an operator (`d`, `c`, `y`) to the text a target covers.
    Operate(Operator, OperatorTarget),
    /// Undo or redo a buffer edit via edit history.
    History(UndoRedoAction),
}
