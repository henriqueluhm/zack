pub(crate) mod bracket;
pub(crate) mod word;

use crate::app::buffer::Buffer;

pub(crate) fn paragraph_start_line(buffer: &Buffer, from_line: usize) -> usize {
    let current_start = {
        let mut line = from_line;

        while line > 0 && !buffer.is_blank_line(line - 1) {
            line -= 1;
        }

        line
    };

    if current_start < from_line {
        return current_start;
    }

    if current_start == 0 {
        return 0;
    }

    let mut line = current_start.saturating_sub(1);

    while line > 0 && buffer.is_blank_line(line) {
        line -= 1;
    }

    while line > 0 && !buffer.is_blank_line(line - 1) {
        line -= 1;
    }

    line
}

pub(crate) fn paragraph_forward_line(buffer: &Buffer, from_line: usize) -> usize {
    let last_line = buffer.len_lines().saturating_sub(1);
    let mut line = from_line;

    while line < last_line && !buffer.is_blank_line(line) {
        line += 1;
    }

    while line < last_line && buffer.is_blank_line(line) {
        line += 1;
    }

    if line > from_line {
        return line.min(last_line);
    }

    let mut next = from_line.saturating_add(1);

    while next < last_line && buffer.is_blank_line(next) {
        next += 1;
    }

    next.min(last_line)
}

#[cfg(test)]
mod tests {
    use crate::app::buffer::Buffer;
    use crate::app::cursor::{Cursor, CursorEvent, Motion};

    fn buffer_with_lines(lines: &[&str]) -> Buffer {
        Buffer::new(lines.join("\n"))
    }

    #[test]
    fn should_move_paragraph_backward_to_previous_block() {
        let buffer = buffer_with_lines(&["para1", "", "para2", "line2"]);
        let mut cursor = Cursor::new();
        cursor.handle_event(CursorEvent::SetPosition { line: 3, col: 2 }, &buffer);

        cursor.handle_event(CursorEvent::Move(Motion::ParagraphBackward), &buffer);

        assert_eq!(cursor.position().line(), 2);
    }

    #[test]
    fn should_move_paragraph_forward_to_next_block() {
        let buffer = buffer_with_lines(&["para1", "line2", "", "para2"]);
        let mut cursor = Cursor::new();

        cursor.handle_event(CursorEvent::Move(Motion::ParagraphForward), &buffer);

        assert_eq!(cursor.position().line(), 3);
    }
}
