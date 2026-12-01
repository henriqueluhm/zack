//! Operators (`d`, `c`, `y`) and the text they act on.
//!
//! Normal mode only knows which keys were pressed, so it emits an
//! [`Operator`] with an [`OperatorTarget`]. [`operator_range`] turns that into a
//! concrete [`Range`] against the buffer, applying Vim's special cases for
//! operators. Everything that differs from "the span the motion covers" is here.

use crate::app::buffer::Buffer;
use crate::app::cursor::{Motion, motions::word};
use crate::types::position::Position;
use crate::types::range::{Range, RangeKind};

/// An action applied to the text a motion covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    /// `d`: yank the text, then remove it.
    Delete,
    /// `c`: yank and remove the text, then enter Insert mode.
    Change,
    /// `y`: copy the text into the register.
    Yank,
}

/// What an operator applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorTarget {
    /// The span from the cursor to where the motion lands (`dw`, `c$`, `yj`).
    Motion(Motion),
    /// The cursor's line, from doubling the operator (`dd`, `cc`, `yy`).
    Line,
    /// An explicit range, such as a visual-mode selection.
    Selection(Range),
}

impl Operator {
    /// The key that starts this operator; pressing it twice targets the line.
    pub fn key(self) -> char {
        match self {
            Self::Delete => 'd',
            Self::Change => 'c',
            Self::Yank => 'y',
        }
    }

    pub fn from_key(ch: char) -> Option<Self> {
        match ch {
            'd' => Some(Self::Delete),
            'c' => Some(Self::Change),
            'y' => Some(Self::Yank),
            _ => None,
        }
    }
}

/// The range `operator` acts on when applied to `target` from `cursor`.
///
/// Returns `None` when the motion cannot move, making the operator a no-op.
pub fn operator_range(
    operator: Operator,
    target: OperatorTarget,
    cursor: Position,
    buffer: &Buffer,
) -> Option<Range> {
    let range = match target {
        OperatorTarget::Line => Range::line(cursor.line()),
        OperatorTarget::Selection(range) => range,
        OperatorTarget::Motion(motion) => {
            if operator == Operator::Change
                && let Some(range) = change_word_range(motion, cursor, buffer)
            {
                return Some(range);
            }

            Range::from_motion(motion, cursor, buffer)?
        }
    };

    Some(match (operator, range.kind()) {
        // `cc` / `cj` replace the lines' text but keep one line, with its indent,
        // to type into.
        (Operator::Change, RangeKind::Linewise) => {
            let first = range.start().line();
            let last = range.end().line().min(buffer.len_lines().saturating_sub(1));

            Range::new(
                Position::new(first, buffer.first_non_blank_col(first)),
                Position::new(last, buffer.max_visible_col(&Position::new(last, 0))),
                RangeKind::Charwise,
            )
        }
        _ => range,
    })
}

/// `cw` / `cW` on a word change only to the end of that word, like `ce`, so the
/// space after it is kept. On whitespace they behave like `dw`, so this returns
/// `None` and the normal range is used.
fn change_word_range(motion: Motion, cursor: Position, buffer: &Buffer) -> Option<Range> {
    let boundary = match motion {
        Motion::WordForward => word::WordBoundary::Small,
        Motion::BigWordForward => word::WordBoundary::Big,
        _ => return None,
    };
    let end = word::end_of_current_word(buffer, cursor, boundary)?;

    Some(Range::new(
        cursor,
        Position::new(end.line(), end.col() + 1),
        RangeKind::Charwise,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    fn text_for(
        operator: Operator,
        target: OperatorTarget,
        cursor: Position,
        text: &str,
    ) -> String {
        let buf = buffer(text);
        let range = operator_range(operator, target, cursor, &buf).expect("range");

        buf.text_in(&range)
    }

    #[test]
    fn should_cover_word_and_trailing_space_for_dw() {
        let text = text_for(
            Operator::Delete,
            OperatorTarget::Motion(Motion::WordForward),
            Position::new(0, 0),
            "foo bar",
        );

        assert_eq!(text, "foo ");
    }

    #[test]
    fn should_stop_at_word_end_for_cw() {
        let text = text_for(
            Operator::Change,
            OperatorTarget::Motion(Motion::WordForward),
            Position::new(0, 0),
            "foo bar",
        );

        assert_eq!(text, "foo");
    }

    #[test]
    fn should_change_single_char_for_cw_on_last_char_of_word() {
        let text = text_for(
            Operator::Change,
            OperatorTarget::Motion(Motion::WordForward),
            Position::new(0, 2),
            "foo bar",
        );

        assert_eq!(text, "o");
    }

    #[test]
    fn should_not_join_lines_for_dw_on_last_word_of_line() {
        let text = text_for(
            Operator::Delete,
            OperatorTarget::Motion(Motion::WordForward),
            Position::new(0, 4),
            "foo bar\n  baz",
        );

        assert_eq!(text, "bar");
    }

    #[test]
    fn should_delete_to_end_of_buffer_for_dw_on_last_word() {
        let text = text_for(
            Operator::Delete,
            OperatorTarget::Motion(Motion::WordForward),
            Position::new(0, 4),
            "foo bar",
        );

        assert_eq!(text, "bar");
    }

    #[test]
    fn should_include_found_char_for_df() {
        let text = text_for(
            Operator::Delete,
            OperatorTarget::Motion(Motion::FindForward(',')),
            Position::new(0, 0),
            "a, b",
        );

        assert_eq!(text, "a,");
    }

    #[test]
    fn should_cover_whole_line_for_dd() {
        let text = text_for(
            Operator::Delete,
            OperatorTarget::Line,
            Position::new(1, 2),
            "a\nbcd\ne",
        );

        assert_eq!(text, "bcd\n");
    }

    #[test]
    fn should_keep_indent_for_cc() {
        let text = text_for(
            Operator::Change,
            OperatorTarget::Line,
            Position::new(0, 0),
            "    body\nnext",
        );

        assert_eq!(text, "body");
    }

    #[test]
    fn should_cover_two_lines_for_dj() {
        let buf = buffer("a\nb\nc");
        let range = operator_range(
            Operator::Delete,
            OperatorTarget::Motion(Motion::Down),
            Position::new(0, 0),
            &buf,
        )
        .expect("range");

        assert_eq!(range.kind(), RangeKind::Linewise);
        assert_eq!(buf.text_in(&range), "a\nb\n");
    }

    #[test]
    fn should_return_none_when_motion_fails() {
        let buf = buffer("abc");

        assert_eq!(
            operator_range(
                Operator::Delete,
                OperatorTarget::Motion(Motion::FindForward('z')),
                Position::new(0, 0),
                &buf,
            ),
            None
        );
    }
}
