//! A normalized span of buffer text, the unit operators act on.

use crate::app::buffer::Buffer;
use crate::app::cursor::{Motion, MotionKind};
use crate::types::position::Position;

/// Whether a range covers characters or whole lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeKind {
    /// From `start` up to, but not including, `end`.
    Charwise,
    /// Every line from `start.line()` through `end.line()`, inclusive.
    Linewise,
}

/// An ordered span of the buffer: `start <= end` always holds.
///
/// For [`RangeKind::Charwise`] the end is exclusive. For [`RangeKind::Linewise`]
/// only the lines matter and both ends are inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    start: Position,
    end: Position,
    kind: RangeKind,
}

impl Range {
    /// Builds a range between two positions in any order.
    pub fn new(a: Position, b: Position, kind: RangeKind) -> Self {
        let (start, end) = if a <= b { (a, b) } else { (b, a) };

        Self { start, end, kind }
    }

    /// The range an operator covers when combined with `motion` from `from`.
    ///
    /// Returns `None` when the motion fails, in which case the operator is a no-op.
    pub fn from_motion(motion: Motion, from: Position, buffer: &Buffer) -> Option<Self> {
        let is_word_forward = matches!(motion, Motion::WordForward | Motion::BigWordForward);
        let target = match motion.target(from, buffer) {
            Some(target) => target,
            // `dw` on the last word of the buffer deletes to its end, even though
            // `w` alone has nowhere to go.
            None if is_word_forward => buffer_end(buffer),
            None => return None,
        };

        Some(match motion.kind() {
            MotionKind::Exclusive => {
                let end = if target > from && target.line() > from.line() {
                    if is_word_forward {
                        // `dw` on a line's last word stops at the end of that line
                        // instead of reaching into the next one.
                        line_end(buffer, from.line())
                    } else if target.col() == 0 {
                        // An exclusive motion ending at column 0 stops at the end of
                        // the previous line, so the newline is not removed.
                        line_end(buffer, target.line() - 1)
                    } else {
                        target
                    }
                } else {
                    target
                };

                Self::new(from, end, RangeKind::Charwise)
            }
            MotionKind::Inclusive => {
                let range = Self::new(from, target, RangeKind::Charwise);
                // Extend past the last character so it is covered by the exclusive end.
                Self {
                    end: Position::new(range.end.line(), range.end.col() + 1),
                    ..range
                }
            }
            MotionKind::Linewise => Self::new(from, target, RangeKind::Linewise),
        })
    }

    /// A linewise range covering the single line `line` (`dd`, `yy`).
    pub fn line(line: usize) -> Self {
        let pos = Position::new(line, 0);

        Self::new(pos, pos, RangeKind::Linewise)
    }

    pub fn start(&self) -> Position {
        self.start
    }

    pub fn end(&self) -> Position {
        self.end
    }

    pub fn kind(&self) -> RangeKind {
        self.kind
    }

    /// True for a charwise range that covers no characters.
    pub fn is_empty(&self) -> bool {
        self.kind == RangeKind::Charwise && self.start == self.end
    }
}

fn line_end(buffer: &Buffer, line: usize) -> Position {
    Position::new(line, buffer.max_visible_col(&Position::new(line, 0)))
}

fn buffer_end(buffer: &Buffer) -> Position {
    line_end(buffer, buffer.len_lines().saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_order_endpoints() {
        let range = Range::new(
            Position::new(2, 1),
            Position::new(0, 4),
            RangeKind::Charwise,
        );

        assert_eq!(range.start(), Position::new(0, 4));
        assert_eq!(range.end(), Position::new(2, 1));
    }

    #[test]
    fn should_exclude_target_for_exclusive_motion() {
        let buf = buffer("foo bar");

        let range =
            Range::from_motion(Motion::WordForward, Position::new(0, 0), &buf).expect("w moves");

        assert_eq!(range.start(), Position::new(0, 0));
        assert_eq!(range.end(), Position::new(0, 4));
        assert_eq!(range.kind(), RangeKind::Charwise);
    }

    #[test]
    fn should_include_target_for_inclusive_motion() {
        let buf = buffer("foo bar");

        let range =
            Range::from_motion(Motion::WordEnd, Position::new(0, 0), &buf).expect("e moves");

        assert_eq!(range.end(), Position::new(0, 3));
    }

    #[test]
    fn should_include_target_when_inclusive_motion_goes_backward() {
        let buf = buffer("(abc)");

        let range =
            Range::from_motion(Motion::MatchBracket, Position::new(0, 4), &buf).expect("% moves");

        assert_eq!(range.start(), Position::new(0, 0));
        assert_eq!(range.end(), Position::new(0, 5));
    }

    #[test]
    fn should_span_whole_lines_for_linewise_motion() {
        let buf = buffer("a\nb\nc");

        let range = Range::from_motion(Motion::Up, Position::new(2, 0), &buf).expect("k moves");

        assert_eq!(range.kind(), RangeKind::Linewise);
        assert_eq!(range.start().line(), 1);
        assert_eq!(range.end().line(), 2);
    }

    #[test]
    fn should_return_none_when_motion_fails() {
        let buf = buffer("abc");

        assert_eq!(
            Range::from_motion(Motion::FindForward('z'), Position::new(0, 0), &buf),
            None
        );
    }

    #[test]
    fn should_report_empty_charwise_range() {
        let pos = Position::new(0, 2);

        assert!(Range::new(pos, pos, RangeKind::Charwise).is_empty());
        assert!(!Range::line(0).is_empty());
    }
}
