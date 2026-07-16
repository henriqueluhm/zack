//! Yank register for normal-mode `yy` / `p` / `P`.

use crate::app::buffer::Buffer;
use crate::types::position::Position;

/// Describes register operations routed through the app event loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterEvent {
    /// Yank a full line into the register (`yy`).
    YankLine { line: usize },
    /// Paste register contents after the cursor (`p`).
    PasteAfter { cursor: Position },
    /// Paste register contents before the cursor (`P`).
    PasteBefore { cursor: Position },
}

/// Internal yank buffer for linewise paste.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Register {
    text: String,
}

impl Register {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn yank_line(&mut self, buffer: &Buffer, line: usize) {
        self.text = buffer.line_yank_text(line);
    }

    pub fn paste_after(&self, buffer: &Buffer, cursor: Position) -> Option<(String, Position)> {
        if self.text.is_empty() {
            return None;
        }

        let position = if cursor.line() + 1 < buffer.len_lines() {
            Position::new(cursor.line() + 1, 0)
        } else {
            Position::new(
                cursor.line(),
                buffer.max_visible_col(&Position::new(cursor.line(), 0)),
            )
        };

        let text = if cursor.line() + 1 >= buffer.len_lines() && !buffer.ends_with_newline() {
            format!("\n{}", self.text)
        } else {
            self.text.clone()
        };

        Some((text, position))
    }

    pub fn paste_before(&self, _buffer: &Buffer, cursor: Position) -> Option<(String, Position)> {
        if self.text.is_empty() {
            return None;
        }

        Some((self.text.clone(), Position::new(cursor.line(), 0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;

    fn buffer(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_store_line_text_on_yank_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();

        register.yank_line(&buf, 1);

        let (text, _) = register
            .paste_after(&buf, Position::new(0, 0))
            .expect("yanked line");
        assert_eq!(text, "beta\n");
    }

    #[test]
    fn should_prepare_paste_below_current_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank_line(&buf, 1);

        let (text, position) = register
            .paste_after(&buf, Position::new(0, 0))
            .expect("paste after");

        assert_eq!(text, "beta\n");
        assert_eq!(position, Position::new(1, 0));
    }

    #[test]
    fn should_prepare_paste_below_last_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank_line(&buf, 1);

        let (text, position) = register
            .paste_after(&buf, Position::new(2, 0))
            .expect("paste after last line");

        assert_eq!(text, "\nbeta\n");
        assert_eq!(position, Position::new(2, 5));
    }

    #[test]
    fn should_prepare_paste_above_current_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank_line(&buf, 1);

        let (text, position) = register
            .paste_before(&buf, Position::new(2, 0))
            .expect("paste before");

        assert_eq!(text, "beta\n");
        assert_eq!(position, Position::new(2, 0));
    }

    #[test]
    fn should_return_none_when_pasting_empty_register() {
        let buf = buffer("hello");
        let register = Register::new();

        assert!(register.paste_after(&buf, Position::new(0, 0)).is_none());
        assert!(register.paste_before(&buf, Position::new(0, 0)).is_none());
    }
}
