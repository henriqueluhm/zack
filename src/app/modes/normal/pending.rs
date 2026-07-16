//! Two-key chord resolution for normal mode (`gg`, `dd`, `f`/`t` targets, etc.).

use crate::event::{AppEvent, BufferEvent, CursorEvent, RegisterEvent};
use crate::types::position::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PendingKey {
    #[default]
    None,
    G,
    D,
    FindForward,
    FindBackward,
    TillForward,
    TillBackward,
    Y,
    Z,
}

impl PendingKey {
    pub(super) fn starter(ch: char) -> Option<Self> {
        match ch {
            'g' => Some(Self::G),
            'd' => Some(Self::D),
            'y' => Some(Self::Y),
            'f' => Some(Self::FindForward),
            'F' => Some(Self::FindBackward),
            't' => Some(Self::TillForward),
            'T' => Some(Self::TillBackward),
            'z' => Some(Self::Z),
            _ => None,
        }
    }
}

pub(super) fn resolve_pending(
    pending: PendingKey,
    ch: char,
    cursor: Position,
) -> Option<Vec<AppEvent>> {
    match pending {
        PendingKey::G if ch == 'g' => Some(vec![AppEvent::Cursor(CursorEvent::MoveToFirstLine)]),
        PendingKey::D if ch == 'd' => Some(vec![AppEvent::Buffer(BufferEvent::DeleteLine {
            line: cursor.line(),
        })]),
        PendingKey::Y if ch == 'y' => Some(vec![AppEvent::Register(RegisterEvent::YankLine {
            line: cursor.line(),
        })]),
        PendingKey::FindForward => Some(vec![AppEvent::Cursor(CursorEvent::FindForward(ch))]),
        PendingKey::FindBackward => Some(vec![AppEvent::Cursor(CursorEvent::FindBackward(ch))]),
        PendingKey::TillForward => Some(vec![AppEvent::Cursor(CursorEvent::TillForward(ch))]),
        PendingKey::TillBackward => Some(vec![AppEvent::Cursor(CursorEvent::TillBackward(ch))]),
        PendingKey::Z if ch == 'z' => Some(vec![AppEvent::Cursor(CursorEvent::ScrollLineCenter)]),
        PendingKey::Z if ch == 't' => Some(vec![AppEvent::Cursor(CursorEvent::ScrollLineTop)]),
        PendingKey::Z if ch == 'b' => Some(vec![AppEvent::Cursor(CursorEvent::ScrollLineBottom)]),
        PendingKey::None => None,
        _ => None,
    }
}
