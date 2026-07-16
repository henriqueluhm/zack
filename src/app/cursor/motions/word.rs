use crate::app::buffer::Buffer;
use crate::types::position::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WordBoundary {
    Small,
    Big,
}

fn is_word_char_for(kind: WordBoundary, c: char) -> bool {
    match kind {
        WordBoundary::Small => c.is_alphanumeric() || c == '_',
        WordBoundary::Big => !c.is_whitespace(),
    }
}

fn is_word_start_for(buffer: &Buffer, position: Position, kind: WordBoundary) -> bool {
    buffer
        .char_at(&position)
        .is_some_and(|c| is_word_char_for(kind, c))
        && (position.col() == 0
            || buffer
                .char_at(&Position::new(position.line(), position.col() - 1))
                .is_none_or(|c| !is_word_char_for(kind, c)))
}

fn is_word_end_for(buffer: &Buffer, position: Position, kind: WordBoundary) -> bool {
    buffer
        .char_at(&position)
        .is_some_and(|c| is_word_char_for(kind, c))
        && buffer.step_forward(position).is_none_or(|next| {
            buffer
                .char_at(&next)
                .is_none_or(|c| !is_word_char_for(kind, c))
        })
}

pub(crate) fn find_next_word_start(
    buffer: &Buffer,
    from: Position,
    kind: WordBoundary,
) -> Option<Position> {
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        if is_word_start_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

pub(crate) fn find_prev_word_start(
    buffer: &Buffer,
    from: Position,
    kind: WordBoundary,
) -> Option<Position> {
    let mut position = from;

    while let Some(prev) = buffer.step_backward(position) {
        position = prev;

        if is_word_start_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

pub(crate) fn find_next_word_end(
    buffer: &Buffer,
    from: Position,
    kind: WordBoundary,
) -> Option<Position> {
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        if is_word_end_for(buffer, position, kind) {
            return Some(position);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;
    use crate::app::cursor::{Cursor, CursorEvent};

    fn buffer_with_lines(lines: &[&str]) -> Buffer {
        Buffer::new(lines.join("\n"))
    }

    #[test]
    fn should_move_word_forward_to_next_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveWordForward, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 6));
    }

    #[test]
    fn should_move_word_backward_to_previous_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetColPosition(8), &buffer);

        cursor.handle_event(CursorEvent::MoveWordBackward, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 6));
    }

    #[test]
    fn should_move_word_end_to_end_of_current_word() {
        let buffer = buffer_with_lines(&["hello world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveWordEnd, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 4));
    }

    #[test]
    fn should_move_big_word_forward_over_punctuation() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveBigWordForward, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 7));
    }

    #[test]
    fn should_move_big_word_backward_to_previous_word() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetColPosition(11), &buffer);

        cursor.handle_event(CursorEvent::MoveBigWordBackward, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 7));
    }

    #[test]
    fn should_move_big_word_end_to_end_of_current_word() {
        let buffer = buffer_with_lines(&["hello, world"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::MoveBigWordEnd, &buffer);

        assert_eq!(cursor.position(), Position::new(0, 5));
    }

    #[test]
    fn should_find_forward_on_same_line() {
        let buffer = buffer_with_lines(&["foo bar baz"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::FindForward('b'), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 4));
    }

    #[test]
    fn should_find_backward_on_same_line() {
        let buffer = buffer_with_lines(&["foo bar baz"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetColPosition(8), &buffer);

        cursor.handle_event(CursorEvent::FindBackward('b'), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 4));
    }

    #[test]
    fn should_till_forward_before_target_char() {
        let buffer = buffer_with_lines(&["foo bar"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::TillForward('b'), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 3));
    }

    #[test]
    fn should_till_backward_after_target_char() {
        let buffer = buffer_with_lines(&["foo bar"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetColPosition(6), &buffer);

        cursor.handle_event(CursorEvent::TillBackward('b'), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 5));
    }
}
