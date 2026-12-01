//! Multi-key sequences in normal mode: `gg`, `zz`, `f{char}`, and operators
//! followed by a motion (`dw`, `cfx`, `ygg`, `dd`).

use crate::app::cursor::Motion;
use crate::app::modes::keys::{FindKind, motion_for_key};
use crate::event::{AppEvent, CursorEvent, Operator, OperatorTarget};

/// Keys typed so far in an unfinished sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PendingKey {
    #[default]
    None,
    /// `g`, waiting for `g`.
    G,
    /// `z`, waiting for `z`, `t` or `b`.
    Z,
    /// `f`/`F`/`t`/`T`, waiting for the character to find.
    Find(FindKind),
    /// `d`/`c`/`y`, waiting for a motion or the same key again.
    Operator(Operator),
    /// `dg`, waiting for the second `g`.
    OperatorG(Operator),
    /// `df`, waiting for the character to find.
    OperatorFind(Operator, FindKind),
}

/// Outcome of feeding one key to a pending sequence.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Resolution {
    /// The sequence is complete.
    Done(Vec<AppEvent>),
    /// The sequence continues; wait for another key.
    Continue(PendingKey),
    /// The key does not continue the sequence; drop it and handle the key normally.
    Cancel,
}

impl PendingKey {
    /// Starts a sequence if `ch` begins one.
    pub(super) fn starter(ch: char) -> Option<Self> {
        match ch {
            'g' => Some(Self::G),
            'z' => Some(Self::Z),
            _ => FindKind::from_key(ch)
                .map(Self::Find)
                .or_else(|| Operator::from_key(ch).map(Self::Operator)),
        }
    }
}

fn move_to(motion: Motion) -> Resolution {
    Resolution::Done(vec![AppEvent::Cursor(CursorEvent::Move(motion))])
}

fn operate(operator: Operator, target: OperatorTarget) -> Resolution {
    Resolution::Done(vec![AppEvent::Operate(operator, target)])
}

pub(super) fn resolve_pending(pending: PendingKey, ch: char) -> Resolution {
    match pending {
        PendingKey::None => Resolution::Cancel,
        PendingKey::G => match ch {
            'g' => move_to(Motion::FirstLine),
            _ => Resolution::Cancel,
        },
        PendingKey::Z => match ch {
            'z' => Resolution::Done(vec![AppEvent::Cursor(CursorEvent::ScrollLineCenter)]),
            't' => Resolution::Done(vec![AppEvent::Cursor(CursorEvent::ScrollLineTop)]),
            'b' => Resolution::Done(vec![AppEvent::Cursor(CursorEvent::ScrollLineBottom)]),
            _ => Resolution::Cancel,
        },
        PendingKey::Find(kind) => move_to(kind.motion(ch)),
        PendingKey::Operator(operator) => {
            if ch == operator.key() {
                operate(operator, OperatorTarget::Line)
            } else if ch == 'g' {
                Resolution::Continue(PendingKey::OperatorG(operator))
            } else if let Some(kind) = FindKind::from_key(ch) {
                Resolution::Continue(PendingKey::OperatorFind(operator, kind))
            } else if let Some(motion) = motion_for_key(ch) {
                operate(operator, OperatorTarget::Motion(motion))
            } else {
                Resolution::Cancel
            }
        }
        PendingKey::OperatorG(operator) => match ch {
            'g' => operate(operator, OperatorTarget::Motion(Motion::FirstLine)),
            _ => Resolution::Cancel,
        },
        PendingKey::OperatorFind(operator, kind) => {
            operate(operator, OperatorTarget::Motion(kind.motion(ch)))
        }
    }
}
