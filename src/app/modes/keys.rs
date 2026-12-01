//! Key tables shared by normal and visual mode.

use crate::app::cursor::Motion;

/// Which of `f`, `F`, `t`, `T` is waiting for its target character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FindKind {
    Forward,
    Backward,
    TillForward,
    TillBackward,
}

impl FindKind {
    pub(crate) fn from_key(ch: char) -> Option<Self> {
        match ch {
            'f' => Some(Self::Forward),
            'F' => Some(Self::Backward),
            't' => Some(Self::TillForward),
            'T' => Some(Self::TillBackward),
            _ => None,
        }
    }

    pub(crate) fn motion(self, target: char) -> Motion {
        match self {
            Self::Forward => Motion::FindForward(target),
            Self::Backward => Motion::FindBackward(target),
            Self::TillForward => Motion::TillForward(target),
            Self::TillBackward => Motion::TillBackward(target),
        }
    }
}

/// Single-key motions, shared by plain cursor movement and operators.
pub(crate) fn motion_for_key(ch: char) -> Option<Motion> {
    Some(match ch {
        'h' => Motion::Left,
        'l' => Motion::Right,
        'j' => Motion::Down,
        'k' => Motion::Up,
        'w' => Motion::WordForward,
        'b' => Motion::WordBackward,
        'e' => Motion::WordEnd,
        'W' => Motion::BigWordForward,
        'B' => Motion::BigWordBackward,
        'E' => Motion::BigWordEnd,
        '0' => Motion::LineStart,
        '$' => Motion::LineEnd,
        '^' => Motion::FirstNonBlank,
        'G' => Motion::LastLine,
        '{' => Motion::ParagraphBackward,
        '}' => Motion::ParagraphForward,
        '%' => Motion::MatchBracket,
        _ => return None,
    })
}
