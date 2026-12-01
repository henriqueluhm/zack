//! Motions as values.
//!
//! A [`Motion`] computes a target [`Position`] from a starting position without
//! mutating anything. The cursor uses it to move; operators (`d`, `c`, `y`) will
//! use it together with [`MotionKind`] to build a [`Range`](crate::types::range::Range).

use super::motions::{self, word::WordBoundary};
use crate::app::buffer::Buffer;
use crate::types::position::Position;

/// A cursor motion that can also serve as an operator target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    LineStart,
    LineEnd,
    FirstNonBlank,
    WordForward,
    WordBackward,
    WordEnd,
    BigWordForward,
    BigWordBackward,
    BigWordEnd,
    FindForward(char),
    FindBackward(char),
    TillForward(char),
    TillBackward(char),
    ParagraphBackward,
    ParagraphForward,
    MatchBracket,
    FirstLine,
    LastLine,
}

/// How an operator treats the span between the start and target of a motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// The character under the target is excluded (`w`, `b`, `h`).
    Exclusive,
    /// The character under the target is included (`e`, `f`, `%`).
    Inclusive,
    /// Every line touched is affected in full (`j`, `k`, `G`).
    Linewise,
}

impl Motion {
    /// Where this motion lands when started at `from`.
    ///
    /// Returns `None` when the motion cannot move (e.g. `f` with no match on the
    /// line, `w` at the end of the buffer). Callers should leave the cursor as-is,
    /// and operators should do nothing.
    pub fn target(self, from: Position, buffer: &Buffer) -> Option<Position> {
        let line = from.line();
        let last_line = buffer.len_lines().saturating_sub(1);
        let on_line = |line: usize| {
            Position::new(
                line,
                buffer.clamp_col_position(&Position::new(line, from.col())),
            )
        };

        match self {
            Self::Left => (from.col() > 0).then(|| Position::new(line, from.col() - 1)),
            Self::Right => (from.col() < buffer.max_visible_col(&from))
                .then(|| Position::new(line, from.col() + 1)),
            Self::Up => (line > 0).then(|| on_line(line - 1)),
            Self::Down => (line < last_line).then(|| on_line(line + 1)),
            Self::LineStart => Some(Position::new(line, 0)),
            Self::LineEnd => Some(Position::new(line, buffer.max_visible_col(&from))),
            Self::FirstNonBlank => Some(Position::new(line, buffer.first_non_blank_col(line))),
            Self::WordForward => {
                motions::word::find_next_word_start(buffer, from, WordBoundary::Small)
            }
            Self::WordBackward => {
                motions::word::find_prev_word_start(buffer, from, WordBoundary::Small)
            }
            Self::WordEnd => motions::word::find_next_word_end(buffer, from, WordBoundary::Small),
            Self::BigWordForward => {
                motions::word::find_next_word_start(buffer, from, WordBoundary::Big)
            }
            Self::BigWordBackward => {
                motions::word::find_prev_word_start(buffer, from, WordBoundary::Big)
            }
            Self::BigWordEnd => motions::word::find_next_word_end(buffer, from, WordBoundary::Big),
            Self::FindForward(ch) => buffer.find_char_forward_on_line(from, ch),
            Self::FindBackward(ch) => buffer.find_char_backward_on_line(from, ch),
            Self::TillForward(ch) => buffer
                .find_char_forward_on_line(from, ch)
                .map(|found| Position::new(line, found.col() - 1)),
            Self::TillBackward(ch) => buffer
                .find_char_backward_on_line(from, ch)
                .map(|found| Position::new(line, found.col() + 1)),
            Self::ParagraphBackward => Some(on_line(motions::paragraph_start_line(buffer, line))),
            Self::ParagraphForward => Some(on_line(motions::paragraph_forward_line(buffer, line))),
            Self::MatchBracket => motions::bracket::find_matching_bracket(buffer, from),
            Self::FirstLine => Some(Position::new(0, 0)),
            Self::LastLine => Some(on_line(last_line)),
        }
    }

    /// How an operator applied with this motion treats the target character.
    pub fn kind(self) -> MotionKind {
        match self {
            Self::Up | Self::Down | Self::FirstLine | Self::LastLine => MotionKind::Linewise,
            Self::WordEnd
            | Self::BigWordEnd
            | Self::FindForward(_)
            | Self::TillForward(_)
            | Self::MatchBracket => MotionKind::Inclusive,
            // `$` is inclusive in Vim, but here its target already sits one past the
            // last character, so treating it as exclusive covers the same text.
            Self::LineEnd
            | Self::Left
            | Self::Right
            | Self::LineStart
            | Self::FirstNonBlank
            | Self::WordForward
            | Self::WordBackward
            | Self::BigWordForward
            | Self::BigWordBackward
            | Self::FindBackward(_)
            | Self::TillBackward(_)
            | Self::ParagraphBackward
            | Self::ParagraphForward => MotionKind::Exclusive,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_return_none_when_motion_cannot_move() {
        let buf = buffer("abc");

        assert_eq!(Motion::Left.target(Position::new(0, 0), &buf), None);
        assert_eq!(Motion::Up.target(Position::new(0, 1), &buf), None);
        assert_eq!(
            Motion::FindForward('z').target(Position::new(0, 0), &buf),
            None
        );
    }

    #[test]
    fn should_stop_before_match_on_till_forward() {
        let buf = buffer("a,b,c");

        assert_eq!(
            Motion::TillForward('c').target(Position::new(0, 0), &buf),
            Some(Position::new(0, 3))
        );
    }

    #[test]
    fn should_stop_after_match_on_till_backward() {
        let buf = buffer("a,b,c");

        assert_eq!(
            Motion::TillBackward('a').target(Position::new(0, 4), &buf),
            Some(Position::new(0, 1))
        );
    }

    #[test]
    fn should_clamp_column_on_vertical_motion() {
        let buf = buffer("abcdef\nxy");

        assert_eq!(
            Motion::Down.target(Position::new(0, 5), &buf),
            Some(Position::new(1, 2))
        );
    }

    #[test]
    fn should_classify_motion_kinds() {
        assert_eq!(Motion::WordForward.kind(), MotionKind::Exclusive);
        assert_eq!(Motion::WordEnd.kind(), MotionKind::Inclusive);
        assert_eq!(Motion::FindForward('x').kind(), MotionKind::Inclusive);
        assert_eq!(Motion::Down.kind(), MotionKind::Linewise);
    }
}
