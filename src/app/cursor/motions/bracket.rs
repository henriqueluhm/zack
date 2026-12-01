use crate::app::buffer::Buffer;
use crate::types::position::Position;

fn bracket_pair(c: char) -> Option<(char, char)> {
    match c {
        '(' | ')' => Some(('(', ')')),
        '[' | ']' => Some(('[', ']')),
        '{' | '}' => Some(('{', '}')),
        _ => None,
    }
}

fn is_open_bracket(c: char) -> bool {
    matches!(c, '(' | '[' | '{')
}

pub(crate) fn find_matching_bracket(buffer: &Buffer, from: Position) -> Option<Position> {
    let ch = buffer.char_at(&from)?;
    let (open, close) = bracket_pair(ch)?;

    if is_open_bracket(ch) {
        find_closing_bracket(buffer, from, open, close)
    } else {
        find_opening_bracket(buffer, from, open, close)
    }
}

fn find_closing_bracket(
    buffer: &Buffer,
    from: Position,
    open: char,
    close: char,
) -> Option<Position> {
    let mut depth = 0;
    let mut position = from;

    while let Some(next) = buffer.step_forward(position) {
        position = next;

        match buffer.char_at(&position) {
            Some(c) if c == open => depth += 1,
            Some(c) if c == close => {
                if depth == 0 {
                    return Some(position);
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    None
}

fn find_opening_bracket(
    buffer: &Buffer,
    from: Position,
    open: char,
    close: char,
) -> Option<Position> {
    let mut depth = 0;
    let mut position = from;

    while let Some(prev) = buffer.step_backward(position) {
        position = prev;

        match buffer.char_at(&position) {
            Some(c) if c == close => depth += 1,
            Some(c) if c == open => {
                if depth == 0 {
                    return Some(position);
                }
                depth -= 1;
            }
            _ => {}
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;
    use crate::app::cursor::{Cursor, CursorEvent, Motion};

    fn buffer_with_lines(lines: &[&str]) -> Buffer {
        Buffer::new(lines.join("\n"))
    }

    #[test]
    fn should_match_closing_bracket_with_percent() {
        let buffer = buffer_with_lines(&["(hello)"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::Move(Motion::MatchBracket), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 6));
    }

    #[test]
    fn should_match_opening_bracket_with_percent() {
        let buffer = buffer_with_lines(&["(hello)"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetColPosition(6), &buffer);

        cursor.handle_event(CursorEvent::Move(Motion::MatchBracket), &buffer);

        assert_eq!(cursor.position(), Position::new(0, 0));
    }
}
